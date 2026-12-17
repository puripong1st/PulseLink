//! Embedded HTTP/1.1 Server (:48280) serving:
//! - Pro Broadcast Studio UI (same frontend for Desktop Window & OBS Custom Browser Dock)
//! - Offline bundled Sarabun WOFF2 fonts (/fonts/*)
//! - Bilingual TH / EN i18n JSON (/i18n/th.json, /i18n/en.json)
//! - Authentic extracted Windows .exe icons (/api/icon?exe=...)
//! - Full REST control API with proper Content-Length multi-packet body handling

use crate::companion;
use crate::config::{AppRoute, SharedState, APP_VERSION};
use crate::updater;
use pulselink_dsp::{AutoDuckConfig, MicDspConfig};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;

const UI_HTML: &[u8] = include_bytes!("../../../ui/index.html");
const I18N_TH: &[u8] = include_bytes!("../../../ui/i18n/th.json");
const I18N_EN: &[u8] = include_bytes!("../../../ui/i18n/en.json");
const FONT_CSS: &[u8] = include_bytes!("../../../ui/fonts/sarabun.css");

const F_400_TH: &[u8] = include_bytes!("../../../ui/fonts/sarabun-400-thai.woff2");
const F_400_LA: &[u8] = include_bytes!("../../../ui/fonts/sarabun-400-latin.woff2");
const F_400_LE: &[u8] = include_bytes!("../../../ui/fonts/sarabun-400-latin-ext.woff2");
const F_500_TH: &[u8] = include_bytes!("../../../ui/fonts/sarabun-500-thai.woff2");
const F_500_LA: &[u8] = include_bytes!("../../../ui/fonts/sarabun-500-latin.woff2");
const F_500_LE: &[u8] = include_bytes!("../../../ui/fonts/sarabun-500-latin-ext.woff2");
const F_600_TH: &[u8] = include_bytes!("../../../ui/fonts/sarabun-600-thai.woff2");
const F_600_LA: &[u8] = include_bytes!("../../../ui/fonts/sarabun-600-latin.woff2");
const F_600_LE: &[u8] = include_bytes!("../../../ui/fonts/sarabun-600-latin-ext.woff2");
const F_700_TH: &[u8] = include_bytes!("../../../ui/fonts/sarabun-700-thai.woff2");
const F_700_LA: &[u8] = include_bytes!("../../../ui/fonts/sarabun-700-latin.woff2");
const F_700_LE: &[u8] = include_bytes!("../../../ui/fonts/sarabun-700-latin-ext.woff2");

#[derive(Serialize)]
struct StateResponse {
    version: String,
    streaming: bool,
    mic_test: bool,
    mic_gate_open: bool,
    capture_mode: String,
    obs_peer: String,
    last_error: String,
    game_packets: u64,
    chat_packets: u64,
    mic_packets: u64,
    game_peak: f32,
    chat_peak: f32,
    mic_peak: f32,
    mic_input_db: f32,
    mic_comp_gr_db: f32,
    duck_gain: f32,
    companion: crate::config::CompanionStatus,
    update_info: crate::config::UpdateInfo,
    config: crate::config::StudioConfig,
    apps: Vec<crate::config::AudioAppInfo>,
    mics: Vec<crate::config::MicDeviceInfo>,
}

#[derive(Deserialize)]
struct StreamReq {
    streaming: bool,
}

#[derive(Deserialize)]
struct MicTestReq {
    enabled: bool,
}

#[derive(Deserialize)]
struct RouteReq {
    exe_name: String,
    route: AppRoute,
}

#[derive(Deserialize)]
struct AppVolReq {
    exe_name: String,
    volume_pct: f32,
}

#[derive(Deserialize)]
struct ProfileReq {
    id: String,
}

#[derive(Deserialize)]
struct ConfigPatch {
    lang: Option<String>,
    volume_unit: Option<String>,
    target_ip: Option<String>,
    game_port: Option<u16>,
    chat_port: Option<u16>,
    mic_port: Option<u16>,
    fec_enabled: Option<bool>,
    auto_start: Option<bool>,
    game_muted: Option<bool>,
    chat_muted: Option<bool>,
    mic_muted: Option<bool>,
    game_volume_pct: Option<f32>,
    chat_volume_pct: Option<f32>,
    mic_volume_pct: Option<f32>,
    mic_device_id: Option<String>,
    mic_mute_hotkey_vk: Option<u32>,
    mic_mute_hotkey_label: Option<String>,
    mic_dsp: Option<MicDspConfig>,
    ducking: Option<AutoDuckConfig>,
}

pub fn start_server(state: Arc<SharedState>) {
    let port = state.config.lock().unwrap().web_port;
    thread::spawn(move || {
        let Ok(listener) = TcpListener::bind(("0.0.0.0", port)) else {
            return;
        };
        for stream in listener.incoming().flatten() {
            let st = state.clone();
            thread::spawn(move || handle_client(stream, st));
        }
    });
}

fn read_http_request(stream: &mut TcpStream) -> Option<(String, String, String)> {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
    let mut data = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let mut header_end = None;
    let mut content_len = 0usize;

    loop {
        let n = match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        data.extend_from_slice(&chunk[..n]);
        if header_end.is_none() {
            if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = Some(pos + 4);
                let hdr_str = String::from_utf8_lossy(&data[..pos]);
                for line in hdr_str.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            content_len = v.trim().parse().unwrap_or(0);
                        }
                    }
                }
            }
        }
        if let Some(hend) = header_end {
            if data.len() >= hend + content_len {
                break;
            }
        }
        if data.len() > 262_144 {
            break;
        }
    }

    let hend = header_end?;
    let hdr_str = String::from_utf8_lossy(&data[..hend]);
    let first = hdr_str.lines().next()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();
    let body = String::from_utf8_lossy(&data[hend..data.len().min(hend + content_len)]).into_owned();
    Some((method, path, body))
}

fn url_decode_simple(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        } else if b[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn handle_client(mut stream: TcpStream, state: Arc<SharedState>) {
    let Some((method, raw_path, body)) = read_http_request(&mut stream) else {
        return;
    };
    let (path, query) = raw_path.split_once('?').unwrap_or((&raw_path, ""));

    match (method.as_str(), path) {
        ("GET", "/") | ("GET", "/index.html") => {
            send(&mut stream, "200 OK", "text/html; charset=utf-8", UI_HTML, false);
        }
        ("GET", "/i18n/th.json") => send(&mut stream, "200 OK", "application/json", I18N_TH, true),
        ("GET", "/i18n/en.json") => send(&mut stream, "200 OK", "application/json", I18N_EN, true),
        ("GET", "/fonts/sarabun.css") => send(&mut stream, "200 OK", "text/css", FONT_CSS, true),
        ("GET", p) if p.starts_with("/fonts/") => {
            let bytes: Option<&[u8]> = match p {
                "/fonts/sarabun-400-thai.woff2" => Some(F_400_TH),
                "/fonts/sarabun-400-latin.woff2" => Some(F_400_LA),
                "/fonts/sarabun-400-latin-ext.woff2" => Some(F_400_LE),
                "/fonts/sarabun-500-thai.woff2" => Some(F_500_TH),
                "/fonts/sarabun-500-latin.woff2" => Some(F_500_LA),
                "/fonts/sarabun-500-latin-ext.woff2" => Some(F_500_LE),
                "/fonts/sarabun-600-thai.woff2" => Some(F_600_TH),
                "/fonts/sarabun-600-latin.woff2" => Some(F_600_LA),
                "/fonts/sarabun-600-latin-ext.woff2" => Some(F_600_LE),
                "/fonts/sarabun-700-thai.woff2" => Some(F_700_TH),
                "/fonts/sarabun-700-latin.woff2" => Some(F_700_LA),
                "/fonts/sarabun-700-latin-ext.woff2" => Some(F_700_LE),
                _ => None,
            };
            if let Some(b) = bytes {
                send(&mut stream, "200 OK", "font/woff2", b, true);
            } else {
                send(&mut stream, "404 Not Found", "text/plain", b"Not Found", false);
            }
        }
        ("GET", "/api/icon") => {
            let exe = query
                .split('&')
                .find_map(|kv| kv.strip_prefix("exe="))
                .map(url_decode_simple)
                .unwrap_or_default()
                .to_lowercase();
            let png = state.icon_cache.lock().unwrap().get(&exe).cloned();
            if let Some(bytes) = png {
                send(&mut stream, "200 OK", "image/png", &bytes, true);
            } else {
                send(&mut stream, "404 Not Found", "text/plain", b"No Icon", false);
            }
        }
        ("GET", "/api/state") => {
            let resp = StateResponse {
                version: APP_VERSION.to_string(),
                streaming: state.streaming.load(Ordering::Relaxed),
                mic_test: state.mic_test_enabled.load(Ordering::Relaxed),
                mic_gate_open: state.mic_gate_open.load(Ordering::Relaxed),
                capture_mode: state.capture_mode_text.lock().unwrap().clone(),
                obs_peer: state.obs_peer_text.lock().unwrap().clone(),
                last_error: state.last_error.lock().unwrap().clone(),
                game_packets: state.game_packets_sent.load(Ordering::Relaxed),
                chat_packets: state.chat_packets_sent.load(Ordering::Relaxed),
                mic_packets: state.mic_packets_sent.load(Ordering::Relaxed),
                game_peak: SharedState::get_f32(&state.game_peak_bits),
                chat_peak: SharedState::get_f32(&state.chat_peak_bits),
                mic_peak: SharedState::get_f32(&state.mic_peak_bits),
                mic_input_db: SharedState::get_f32(&state.mic_input_db_bits),
                mic_comp_gr_db: SharedState::get_f32(&state.mic_comp_gr_bits),
                duck_gain: SharedState::get_f32(&state.duck_gain_bits),
                companion: state.companion.lock().unwrap().clone(),
                update_info: state.update_info.lock().unwrap().clone(),
                config: state.config.lock().unwrap().clone(),
                apps: state.apps.lock().unwrap().clone(),
                mics: state.mics.lock().unwrap().clone(),
            };
            let json = serde_json::to_vec(&resp).unwrap_or_else(|_| b"{}".to_vec());
            send(&mut stream, "200 OK", "application/json", &json, false);
        }
        ("POST", "/api/stream") => {
            if let Ok(r) = serde_json::from_str::<StreamReq>(&body) {
                state.streaming.store(r.streaming, Ordering::Relaxed);
                state.config_dirty.store(true, Ordering::Relaxed);
            }
            send(&mut stream, "200 OK", "application/json", b"{\"ok\":true}", false);
        }
        ("POST", "/api/mic_test") => {
            if let Ok(r) = serde_json::from_str::<MicTestReq>(&body) {
                state.mic_test_enabled.store(r.enabled, Ordering::Relaxed);
            }
            send(&mut stream, "200 OK", "application/json", b"{\"ok\":true}", false);
        }
        ("POST", "/api/config") => {
            if let Ok(p) = serde_json::from_str::<ConfigPatch>(&body) {
                let mut cfg = state.config.lock().unwrap();
                if let Some(v) = p.lang { cfg.lang = v; }
                if let Some(v) = p.volume_unit { cfg.volume_unit = v; }
                if let Some(v) = p.target_ip { cfg.target_ip = v; }
                if let Some(v) = p.game_port { cfg.game_port = v; }
                if let Some(v) = p.chat_port { cfg.chat_port = v; }
                if let Some(v) = p.mic_port { cfg.mic_port = v; }
                if let Some(v) = p.fec_enabled { cfg.fec_enabled = v; }
                if let Some(v) = p.auto_start { cfg.auto_start = v; }
                if let Some(v) = p.game_muted { cfg.game_muted = v; }
                if let Some(v) = p.chat_muted { cfg.chat_muted = v; }
                if let Some(v) = p.mic_muted { cfg.mic_muted = v; }
                if let Some(v) = p.game_volume_pct { cfg.game_volume_pct = v.clamp(0.0, 200.0); }
                if let Some(v) = p.chat_volume_pct { cfg.chat_volume_pct = v.clamp(0.0, 200.0); }
                if let Some(v) = p.mic_volume_pct { cfg.mic_volume_pct = v.clamp(0.0, 200.0); }
                if let Some(v) = p.mic_device_id { cfg.mic_device_id = v; }
                if let Some(v) = p.mic_mute_hotkey_vk { cfg.mic_mute_hotkey_vk = v; }
                if let Some(v) = p.mic_mute_hotkey_label { cfg.mic_mute_hotkey_label = v; }
                if let Some(v) = p.mic_dsp { cfg.mic_dsp = v; }
                if let Some(v) = p.ducking { cfg.ducking = v; }
                cfg.save_into_active_profile();
                state.config_dirty.store(true, Ordering::Relaxed);
            }
            send(&mut stream, "200 OK", "application/json", b"{\"ok\":true}", false);
        }
        ("POST", "/api/app_route") => {
            if let Ok(r) = serde_json::from_str::<RouteReq>(&body) {
                let key = r.exe_name.trim().to_lowercase();
                if !key.is_empty() {
                    let mut cfg = state.config.lock().unwrap();
                    if r.route == AppRoute::Game {
                        cfg.app_routes.remove(&key);
                    } else {
                        cfg.app_routes.insert(key, r.route);
                    }
                    cfg.save_into_active_profile();
                    state.config_dirty.store(true, Ordering::Relaxed);
                }
            }
            send(&mut stream, "200 OK", "application/json", b"{\"ok\":true}", false);
        }
        ("POST", "/api/app_vol") => {
            if let Ok(r) = serde_json::from_str::<AppVolReq>(&body) {
                let key = r.exe_name.trim().to_lowercase();
                if !key.is_empty() {
                    let mut cfg = state.config.lock().unwrap();
                    cfg.app_volumes_pct.insert(key, r.volume_pct.clamp(0.0, 200.0));
                    cfg.save_into_active_profile();
                    state.config_dirty.store(true, Ordering::Relaxed);
                }
            }
            send(&mut stream, "200 OK", "application/json", b"{\"ok\":true}", false);
        }
        ("POST", "/api/profile") => {
            if let Ok(r) = serde_json::from_str::<ProfileReq>(&body) {
                let mut cfg = state.config.lock().unwrap();
                cfg.apply_profile(&r.id);
                state.config_dirty.store(true, Ordering::Relaxed);
            }
            send(&mut stream, "200 OK", "application/json", b"{\"ok\":true}", false);
        }
        ("POST", "/api/sunshine_restart") => {
            companion::restart_sunshine_service();
            send(&mut stream, "200 OK", "application/json", b"{\"ok\":true}", false);
        }
        ("POST", "/api/check_update") => {
            updater::check_for_updates_async(state.clone());
            send(&mut stream, "200 OK", "application/json", b"{\"ok\":true}", false);
        }
        ("POST", "/api/install_update") => {
            updater::download_and_install_update_async(state.clone());
            send(&mut stream, "200 OK", "application/json", b"{\"ok\":true}", false);
        }
        _ => send(&mut stream, "404 Not Found", "text/plain", b"Not Found", false),
    }
}

fn send(stream: &mut TcpStream, status: &str, ct: &str, body: &[u8], cache: bool) {
    let cc = if cache { "public, max-age=86400" } else { "no-store" };
    let hdr = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nCache-Control: {cc}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
}
