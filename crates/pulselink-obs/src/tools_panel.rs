//! On-Demand Zero-Idle Local HTTP Server & App-Mode Launcher for OBS Tools → PulseLink Settings.
//! Starts ONLY when clicked in OBS Tools menu and shuts down automatically ~1.2s after closing the window.

use crate::telemetry::{
    current_dll_path, get_discovered_sender, run_diagnostics, snapshot_sources, trigger_test_tone,
    uptime_ms, PLUGIN_VERSION,
};
use crate::updater::{
    check_for_updates_async, download_and_apply_update_async, get_update_status, is_update_busy,
};
use serde_json::json;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

const DEFAULT_PANEL_PORT: u16 = 48285;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const IDLE_SHUTDOWN_MS: u64 = 12_000;
const CLOSE_GRACE_MS: u64 = 1_200;

const TOOLS_UI_HTML: &str = include_str!("tools_ui.html");

static PANEL_RUNNING: AtomicBool = AtomicBool::new(false);
static PANEL_STOP: AtomicBool = AtomicBool::new(false);
static PANEL_PORT: AtomicU16 = AtomicU16::new(0);
static LAST_ACTIVITY_MS: AtomicU64 = AtomicU64::new(0);
static CLOSE_DEADLINE_MS: AtomicU64 = AtomicU64::new(0);

pub fn stop_panel_server() {
    PANEL_STOP.store(true, Ordering::Relaxed);
}

/// Start the on-demand server (if not already running) and open the compact Obsidian Dark window.
/// Returns immediately so OBS's UI thread never stalls.
pub fn open_panel() {
    PANEL_STOP.store(false, Ordering::Relaxed);
    CLOSE_DEADLINE_MS.store(0, Ordering::Relaxed);
    LAST_ACTIVITY_MS.store(uptime_ms(), Ordering::Relaxed);

    if PANEL_RUNNING.load(Ordering::Acquire) {
        let port = PANEL_PORT.load(Ordering::Acquire);
        if port > 0 {
            thread::spawn(move || launch_panel_window(port));
            return;
        }
    }

    let listener = TcpListener::bind(("127.0.0.1", DEFAULT_PANEL_PORT))
        .or_else(|_| TcpListener::bind("127.0.0.1:0"));
    let Ok(listener) = listener else {
        return;
    };
    let port = listener
        .local_addr()
        .map(|a| a.port())
        .unwrap_or(DEFAULT_PANEL_PORT);
    let _ = listener.set_nonblocking(true);

    PANEL_PORT.store(port, Ordering::Release);
    PANEL_RUNNING.store(true, Ordering::Release);

    thread::spawn(move || run_panel_server(listener));
    thread::spawn(move || launch_panel_window(port));
}

/// Public helper for unit / integration testing without launching a browser window.
#[cfg(test)]
pub fn start_panel_server_headless(bind_port: u16) -> Option<u16> {
    PANEL_STOP.store(false, Ordering::Relaxed);
    CLOSE_DEADLINE_MS.store(0, Ordering::Relaxed);
    LAST_ACTIVITY_MS.store(uptime_ms(), Ordering::Relaxed);

    let listener = TcpListener::bind(("127.0.0.1", bind_port)).ok()?;
    let port = listener.local_addr().ok()?.port();
    let _ = listener.set_nonblocking(true);
    PANEL_PORT.store(port, Ordering::Release);
    PANEL_RUNNING.store(true, Ordering::Release);
    thread::spawn(move || run_panel_server(listener));
    Some(port)
}

#[cfg(test)]
pub fn is_panel_running() -> bool {
    PANEL_RUNNING.load(Ordering::Acquire)
}

fn launch_panel_window(port: u16) {
    let url = format!("http://127.0.0.1:{port}/");
    let profile_dir = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("PulseLink")
        .join("obs-tools-ui");
    let _ = std::fs::create_dir_all(&profile_dir);

    let candidates = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe",
    ];

    for exe in candidates {
        if std::path::Path::new(exe).exists() {
            let launched = Command::new(exe)
                .arg(format!("--app={url}"))
                .arg("--window-size=720,780")
                .arg(format!("--user-data-dir={}", profile_dir.display()))
                .arg("--no-first-run")
                .arg("--disable-extensions")
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
            if launched.is_ok() {
                return;
            }
        }
    }

    // Fallback: open in default system browser
    let _ = Command::new("cmd")
        .args(["/C", "start", "", &url])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

fn run_panel_server(listener: TcpListener) {
    while !PANEL_STOP.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _addr)) => {
                LAST_ACTIVITY_MS.store(uptime_ms(), Ordering::Relaxed);
                handle_client(stream);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                let now = uptime_ms();
                if !is_update_busy() {
                    let close_at = CLOSE_DEADLINE_MS.load(Ordering::Relaxed);
                    if close_at > 0 && now >= close_at {
                        break;
                    }
                    let last = LAST_ACTIVITY_MS.load(Ordering::Relaxed);
                    if now.saturating_sub(last) > IDLE_SHUTDOWN_MS {
                        break;
                    }
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(_) => {
                thread::sleep(Duration::from_millis(50));
            }
        }
    }

    PANEL_RUNNING.store(false, Ordering::Release);
    PANEL_PORT.store(0, Ordering::Release);
}

fn send_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn handle_client(mut stream: TcpStream) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1000)));

    let mut req_buf = [0u8; 4096];
    let Ok(n) = stream.read(&mut req_buf) else {
        return;
    };
    if n == 0 {
        return;
    }

    let req_str = String::from_utf8_lossy(&req_buf[..n]);
    let first_line = req_str.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("/");
    let (path, query) = raw_target
        .split_once('?')
        .unwrap_or((raw_target, ""));

    // Any normal request cancels a pending window-close grace timer (e.g. user pressed F5 refresh).
    if path != "/api/close" {
        CLOSE_DEADLINE_MS.store(0, Ordering::Relaxed);
    }

    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => {
            send_response(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                TOOLS_UI_HTML.as_bytes(),
            );
        }
        ("GET", "/api/status") => {
            let sender = get_discovered_sender();
            let (audio_sources, cam_sources) = snapshot_sources();
            let update = get_update_status();
            let now = uptime_ms();
            let sender_seen_ago_s = if sender.last_seen_ms > 0 {
                Some(now.saturating_sub(sender.last_seen_ms) / 1000)
            } else {
                None
            };
            let payload = json!({
                "plugin_version": format!("v{PLUGIN_VERSION}"),
                "dll_path": current_dll_path().map(|p| p.display().to_string()).unwrap_or_default(),
                "discovered": {
                    "ip": sender.ip,
                    "hostname": sender.hostname,
                    "game_port": sender.game_port,
                    "chat_port": sender.chat_port,
                    "mic_port": sender.mic_port,
                    "web_port": sender.web_port,
                    "seen_ago_s": sender_seen_ago_s,
                },
                "audio_sources": audio_sources,
                "cam_sources": cam_sources,
                "update": update,
            });
            send_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                payload.to_string().as_bytes(),
            );
        }
        ("POST", "/api/diagnostics") => {
            let report = run_diagnostics();
            let body = serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_string());
            send_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                body.as_bytes(),
            );
        }
        ("POST", "/api/test-tone") => {
            let target_id = query
                .split('&')
                .find_map(|kv| kv.strip_prefix("id="))
                .and_then(|v| v.parse::<u64>().ok());
            let triggered = trigger_test_tone(target_id);
            let payload = json!({
                "ok": triggered > 0,
                "triggered_sources": triggered,
            });
            send_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                payload.to_string().as_bytes(),
            );
        }
        ("POST", "/api/update/check") => {
            check_for_updates_async();
            let payload = json!({ "ok": true, "update": get_update_status() });
            send_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                payload.to_string().as_bytes(),
            );
        }
        ("POST", "/api/update/apply") => match download_and_apply_update_async() {
            Ok(()) => {
                let payload = json!({ "ok": true, "update": get_update_status() });
                send_response(
                    &mut stream,
                    "200 OK",
                    "application/json; charset=utf-8",
                    payload.to_string().as_bytes(),
                );
            }
            Err(err) => {
                let payload = json!({ "ok": false, "error": err });
                send_response(
                    &mut stream,
                    "400 Bad Request",
                    "application/json; charset=utf-8",
                    payload.to_string().as_bytes(),
                );
            }
        },
        ("POST", "/api/close") => {
            CLOSE_DEADLINE_MS.store(uptime_ms() + CLOSE_GRACE_MS, Ordering::Relaxed);
            send_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                br#"{"ok":true}"#,
            );
        }
        _ => {
            send_response(
                &mut stream,
                "404 Not Found",
                "application/json; charset=utf-8",
                br#"{"error":"not_found"}"#,
            );
        }
    }
}
