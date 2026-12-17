//! Self-Updating GitHub Release Checker & SHA-256 Verified Installer Launcher (WinHTTP + BCrypt).

use crate::config::{SharedState, UpdateInfo, APP_VERSION, GITHUB_REPO};
use serde::Deserialize;
use std::ffi::c_void;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::thread;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::Security::Cryptography::{
    BCryptCloseAlgorithmProvider, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash,
    BCryptHashData, BCryptOpenAlgorithmProvider, BCRYPT_ALG_HANDLE, BCRYPT_HASH_HANDLE,
    BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS, BCRYPT_SHA256_ALGORITHM,
};

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

fn parse_semver(s: &str) -> (u32, u32, u32) {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.');
    let major = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let patch = parts
        .next()
        .and_then(|p| p.split('-').next())
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    (major, minor, patch)
}

fn https_get(host: &str, path: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    unsafe {
        let ua = HSTRING::from(format!("PulseLink/{APP_VERSION}"));
        let session = WinHttpOpen(
            &ua,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let h_host = HSTRING::from(host);
        let connect = WinHttpConnect(session, &h_host, 443, 0);
        if connect.is_null() {
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpConnect failed".to_string());
        }
        let h_path = HSTRING::from(path);
        let req = WinHttpOpenRequest(
            connect,
            w!("GET"),
            &h_path,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if req.is_null() {
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpOpenRequest failed".to_string());
        }
        let headers = w!("Accept: application/vnd.github+json\r\n");
        if WinHttpSendRequest(req, Some(headers.as_wide()), None, 0, 0, 0).is_err()
            || WinHttpReceiveResponse(req, std::ptr::null_mut()).is_err()
        {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("GitHub network unreachable".to_string());
        }

        let mut status: u32 = 0;
        let mut slen: u32 = 4;
        let _ = WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut slen,
            std::ptr::null_mut(),
        );

        let mut body = Vec::new();
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(req, &mut avail).is_err() || avail == 0 {
                break;
            }
            let chunk = (avail as usize).min(32768);
            let mut buf = vec![0u8; chunk];
            let mut read: u32 = 0;
            if WinHttpReadData(req, buf.as_mut_ptr() as *mut c_void, chunk as u32, &mut read)
                .is_err()
                || read == 0
            {
                break;
            }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() > max_bytes {
                break;
            }
        }

        let _ = WinHttpCloseHandle(req);
        let _ = WinHttpCloseHandle(connect);
        let _ = WinHttpCloseHandle(session);

        if status != 200 {
            return Err(format!("HTTP {status}"));
        }
        Ok(body)
    }
}

fn sha256_hex(data: &[u8]) -> Option<String> {
    unsafe {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        BCryptOpenAlgorithmProvider(
            &mut alg,
            BCRYPT_SHA256_ALGORITHM,
            None,
            BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0),
        )
        .ok()
        .ok()?;
        let mut hash = BCRYPT_HASH_HANDLE::default();
        if BCryptCreateHash(alg, &mut hash, None, None, 0).is_err() {
            let _ = BCryptCloseAlgorithmProvider(alg, 0);
            return None;
        }
        let ok1 = BCryptHashData(hash, data, 0).is_ok();
        let mut digest = [0u8; 32];
        let ok2 = ok1 && BCryptFinishHash(hash, &mut digest, 0).is_ok();
        let _ = BCryptDestroyHash(hash);
        let _ = BCryptCloseAlgorithmProvider(alg, 0);
        if !ok2 {
            return None;
        }
        Some(digest.iter().map(|b| format!("{b:02x}")).collect())
    }
}

fn split_https_url(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix("https://")?;
    let idx = rest.find('/')?;
    Some((rest[..idx].to_string(), rest[idx..].to_string()))
}

pub fn check_for_updates_async(state: Arc<SharedState>) {
    {
        if let Ok(mut u) = state.update_info.lock() {
            if u.state == "checking" || u.state == "downloading" {
                return;
            }
            u.state = "checking".to_string();
            u.message = "Checking GitHub Releases…".to_string();
        }
    }

    thread::spawn(move || {
        let path = format!("/repos/{GITHUB_REPO}/releases/latest");
        let parsed = https_get("api.github.com", &path, 262_144)
            .and_then(|bytes| String::from_utf8(bytes).map_err(|_| "Invalid UTF-8".to_string()))
            .and_then(|txt| serde_json::from_str::<GithubRelease>(&txt).map_err(|e| e.to_string()));

        let info = match parsed {
            Ok(rel) => {
                let cur = parse_semver(APP_VERSION);
                let lat = parse_semver(&rel.tag_name);
                let installer_url = rel
                    .assets
                    .iter()
                    .find(|a| a.name.to_lowercase().contains("setup") && a.name.ends_with(".exe"))
                    .or_else(|| rel.assets.iter().find(|a| a.name.ends_with(".exe")))
                    .map(|a| a.browser_download_url.clone())
                    .unwrap_or_else(|| rel.html_url.clone());
                let sha256_url = rel
                    .assets
                    .iter()
                    .find(|a| a.name.to_uppercase().contains("SHA256"))
                    .map(|a| a.browser_download_url.clone())
                    .unwrap_or_default();

                if lat > cur {
                    UpdateInfo {
                        state: "available".to_string(),
                        current_version: format!("v{APP_VERSION}"),
                        latest_version: rel.tag_name.clone(),
                        release_url: rel.html_url,
                        installer_url,
                        sha256_url,
                        message: format!("New version {} available", rel.tag_name),
                    }
                } else {
                    UpdateInfo {
                        state: "up_to_date".to_string(),
                        current_version: format!("v{APP_VERSION}"),
                        latest_version: rel.tag_name,
                        release_url: rel.html_url,
                        installer_url,
                        sha256_url,
                        message: format!("Up to date (v{APP_VERSION})"),
                    }
                }
            }
            Err(e) => UpdateInfo {
                state: "error".to_string(),
                current_version: format!("v{APP_VERSION}"),
                latest_version: String::new(),
                release_url: format!("https://github.com/{GITHUB_REPO}/releases/latest"),
                installer_url: String::new(),
                sha256_url: String::new(),
                message: format!("Update check failed: {e}"),
            },
        };

        if let Ok(mut u) = state.update_info.lock() {
            *u = info;
        }
    });
}

/// Download the latest PulseLink-Setup.exe into %TEMP%, verify SHA-256 (when available), and launch it.
pub fn download_and_install_update_async(state: Arc<SharedState>) {
    let (installer_url, sha256_url, latest_ver) = {
        let mut u = state.update_info.lock().unwrap();
        if u.installer_url.is_empty() || u.state == "downloading" {
            return;
        }
        u.state = "downloading".to_string();
        u.message = format!("Downloading {}…", u.latest_version);
        (
            u.installer_url.clone(),
            u.sha256_url.clone(),
            u.latest_version.clone(),
        )
    };

    thread::spawn(move || {
        let res: Result<PathBuf, String> = (|| {
            let (host, path) = split_https_url(&installer_url)
                .ok_or_else(|| "Invalid installer URL".to_string())?;
            let bytes = https_get(&host, &path, 40 * 1024 * 1024)?;
            if bytes.len() < 10_000 {
                return Err("Downloaded file too small".to_string());
            }

            // Optional SHA-256 verification against SHA256SUMS.txt
            if !sha256_url.is_empty() {
                if let Some((sh, sp)) = split_https_url(&sha256_url) {
                    if let Ok(sum_bytes) = https_get(&sh, &sp, 65_536) {
                        let sum_txt = String::from_utf8_lossy(&sum_bytes).to_lowercase();
                        if let Some(actual) = sha256_hex(&bytes) {
                            if !sum_txt.contains(&actual) {
                                return Err("SHA-256 verification mismatch".to_string());
                            }
                        }
                    }
                }
            }

            let dir = std::env::temp_dir().join("PulseLinkUpdate");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let fname = installer_url
                .rsplit('/')
                .next()
                .unwrap_or("PulseLink-Setup.exe");
            let dest = dir.join(fname);
            std::fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
            Ok(dest)
        })();

        match res {
            Ok(exe_path) => {
                if let Ok(mut u) = state.update_info.lock() {
                    u.state = "installing".to_string();
                    u.message = format!("Launching {latest_ver} installer…");
                }
                let _ = Command::new(&exe_path).spawn();
            }
            Err(err) => {
                if let Ok(mut u) = state.update_info.lock() {
                    u.state = "error".to_string();
                    u.message = format!("Auto-update failed: {err}");
                }
            }
        }
    });
}
