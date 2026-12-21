//! Embedded HTTP/1.1 Server (:48280) serving:
//! - Pro Broadcast Studio UI (4-Tab Simple/Advanced UI for Desktop Window & OBS Custom Browser Dock)
//! - Offline bundled Sarabun WOFF2 fonts (/fonts/*) & Bilingual TH/EN i18n JSON
//! - Authentic extracted Windows .exe icons (/api/icon?exe=...)
//! - Native OBS Binary Camera Stream (/stream/cam — PLKC framed MJPEG, zero extra firewall ports!)
//! - Live UI Camera Preview (/api/cam/preview — multipart MJPEG, auto-stops when leaving Camera tab!)
//! - Full REST control API (Audio, Mic RNNoise/Presets, Custom Profiles, Game Rules, Cues, Camera)

use crate::camera::{self, CamViewerGuard};
use crate::companion;
use crate::config::{AppRoute, AudioCueConfig, CameraConfig, SharedState, APP_VERSION};
use crate::updater;
use pulselink_dsp::{AutoDuckConfig, CueKind, MicDspConfig};
use pulselink_proto::{CamFrameHeader, CAM_FLAG_MIRROR, CAM_FLAG_PRIVACY_MUTED};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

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
    obs_peer_is_wifi: bool,
    effective_target_ip: String,
    effective_fec: bool,
    auto_profile_game: String,
    last_error: String,
    game_packets: u64,
    chat_packets: u64,
    music_packets: u64,
    mic_packets: u64,
    return_packets: u64,
    return_active: bool,
    cam_dropped_frames: u64,
    game_peak: f32,
    chat_peak: f32,
    music_peak: f32,
    mic_peak: f32,
    return_peak: f32,
    mic_input_db: f32,
    mic_comp_gr_db: f32,
    duck_gain: f32,
    companion: crate::config::CompanionStatus,
    update_info: crate::config::UpdateInfo,
    config: crate::config::StudioConfig,
    apps: Vec<crate::config::AudioAppInfo>,
    running_exes: Vec<String>,
    mics: Vec<crate::config::MicDeviceInfo>,
    cameras: Vec<crate::config::CameraDeviceInfo>,
    camera_status: crate::config::CameraStatus,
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
struct CreateProfileReq {
    name: String,
}

#[derive(Deserialize)]
struct RenameProfileReq {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct GameRuleAddReq {
    exe_name: String,
    profile_id: String,
}

#[derive(Deserialize)]
struct GameRuleRemoveReq {
    exe_name: String,
}

#[derive(Deserialize)]
struct VoicePresetReq {
    preset: String,
}

#[derive(Deserialize)]
struct ConfigPatch {
    lang: Option<String>,
    volume_unit: Option<String>,
    advanced_mode: Option<bool>,
    target_ip: Option<String>,
    game_port: Option<u16>,
    chat_port: Option<u16>,
    music_port: Option<u16>,
    mic_port: Option<u16>,
    return_port: Option<u16>,
    fec_enabled: Option<bool>,
    network_mode: Option<String>,
    frame_ms: Option<u32>,
    obs_auto_standby: Option<bool>,
    dtx_silence_skip: Option<bool>,
    auto_start: Option<bool>,
    game_muted: Option<bool>,
    chat_muted: Option<bool>,
    music_muted: Option<bool>,
    mic_muted: Option<bool>,
    return_enabled: Option<bool>,
    return_muted: Option<bool>,
    game_volume_pct: Option<f32>,
    chat_volume_pct: Option<f32>,
    music_volume_pct: Option<f32>,
    mic_volume_pct: Option<f32>,
    return_volume_pct: Option<f32>,
    mic_device_id: Option<String>,
    mic_mute_hotkey_vk: Option<u32>,
    mic_mute_hotkey_label: Option<String>,
    mic_dsp: Option<MicDspConfig>,
    ducking: Option<AutoDuckConfig>,
    default_profile_id: Option<String>,
    cues: Option<AudioCueConfig>,
    camera: Option<CameraConfig>,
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

/// Read one HTTP/1.1 request from a persistent keep-alive buffer.
/// Returns `(method, raw_path, body, keep_alive)`.
fn read_http_request(
    stream: &mut TcpStream,
    buf: &mut Vec<u8>,
) -> Option<(String, String, String, bool)> {
    let mut chunk = [0u8; 4096];
    let mut header_end = None;
    let mut content_len = 0usize;
    let mut keep_alive = true;

    loop {
        if header_end.is_none() {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = Some(pos + 4);
                let hdr_str = String::from_utf8_lossy(&buf[..pos]);
                for line in hdr_str.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        let kl = k.trim();
                        if kl.eq_ignore_ascii_case("content-length") {
                            content_len = v.trim().parse().unwrap_or(0);
                        } else if kl.eq_ignore_ascii_case("connection") {
                            if v.to_ascii_lowercase().contains("close") {
                                keep_alive = false;
                            }
                        }
                    }
                }
            }
        }
        if let Some(hend) = header_end {
            if buf.len() >= hend + content_len {
                break;
            }
        }
        if buf.len() > 262_144 {
            return None;
        }
        let n = match stream.read(&mut chunk) {
            Ok(0) => return None,
            Ok(n) => n,
            Err(_) => return None,
        };
        buf.extend_from_slice(&chunk[..n]);
    }

    let hend = header_end?;
    let total = hend + content_len;
    let hdr_str = String::from_utf8_lossy(&buf[..hend]);
    let first = hdr_str.lines().next()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();
    if let Some(ver) = parts.next() {
        if ver.eq_ignore_ascii_case("HTTP/1.0") {
            keep_alive = false;
        }
    }
    let body = String::from_utf8_lossy(&buf[hend..total]).into_owned();
    buf.drain(..total);
    Some((method, path, body, keep_alive))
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

fn serve_obs_cam_stream(mut stream: TcpStream, state: Arc<SharedState>) {
    let _ = stream.set_nodelay(true);
    // Tighter write timeout (1.2s) + latest-frame drop prevents TCP bufferbloat lag on Wi-Fi 6!
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1200)));

    let hdr = "HTTP/1.1 200 OK\r\nContent-Type: application/x-pulselink-cam\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n";
    if stream.write_all(hdr.as_bytes()).is_err() {
        return;
    }

    // RAII guard increments OBS viewer count; dropping it on disconnect turns webcam LED OFF!
    let _guard = CamViewerGuard::acquire(true);
    let hub = camera::hub();
    let mut last_seq = 0u64;
    let mut last_keepalive = Instant::now();

    loop {
        if let Some(frame) = hub.wait_next_frame(last_seq, Duration::from_millis(500)) {
            // Wi-Fi Congestion Latest-Frame Drop: if a newer frame is already published, skip stale one!
            if hub.latest_seq() > frame.seq && !frame.privacy_muted {
                last_seq = frame.seq;
                state.cam_dropped_frames.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            last_seq = frame.seq;
            let mut flags = 0u8;
            if frame.privacy_muted {
                flags |= CAM_FLAG_PRIVACY_MUTED;
            }
            if frame.mirror {
                flags |= CAM_FLAG_MIRROR;
            }
            let payload_len = if frame.privacy_muted {
                0
            } else {
                frame.jpeg.len() as u32
            };
            let pkt_hdr = CamFrameHeader {
                flags,
                width: frame.width,
                height: frame.height,
                fps: frame.fps,
                sync_offset_ms: frame.lip_sync_ms,
                payload_len,
            };
            if stream.write_all(&pkt_hdr.encode()).is_err() {
                break;
            }
            if payload_len > 0 && stream.write_all(&frame.jpeg).is_err() {
                break;
            }
            last_keepalive = Instant::now();
        } else if last_keepalive.elapsed() >= Duration::from_secs(1) {
            // Periodic privacy/keepalive heartbeat detects closed OBS TCP socket promptly
            let cfg = state.config.lock().unwrap().camera.clone();
            let mut flags = 0u8;
            if cfg.privacy_muted || !cfg.enabled {
                flags |= CAM_FLAG_PRIVACY_MUTED;
            }
            if cfg.mirror {
                flags |= CAM_FLAG_MIRROR;
            }
            let hb = CamFrameHeader {
                flags,
                width: cfg.width.min(3840) as u16,
                height: cfg.height.min(2160) as u16,
                fps: cfg.fps.min(120) as u16,
                sync_offset_ms: cfg.lip_sync_ms.clamp(-500, 500) as i16,
                payload_len: 0,
            };
            if stream.write_all(&hb.encode()).is_err() {
                break;
            }
            last_keepalive = Instant::now();
        }
    }
}

fn is_tcp_peer_closed(stream: &TcpStream) -> bool {
    let mut b = [0u8; 1];
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1)));
    match stream.peek(&mut b) {
        Ok(0) => true,
        Ok(_) => false,
        Err(e)
            if e.kind() == std::io::ErrorKind::WouldBlock
                || e.kind() == std::io::ErrorKind::TimedOut =>
        {
            false
        }
        Err(_) => true,
    }
}

fn serve_mjpeg_preview(mut stream: TcpStream) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

    let hdr = "HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=pulselinkframe\r\nCache-Control: no-store, no-cache\r\nConnection: close\r\n\r\n";
    if stream.write_all(hdr.as_bytes()).is_err() {
        return;
    }

    let _guard = CamViewerGuard::acquire(false);
    let hub = camera::hub();
    let mut last_seq = 0u64;
    let mut last_sent = Instant::now() - Duration::from_millis(100);

    loop {
        if is_tcp_peer_closed(&stream) {
            break;
        }
        if let Some(frame) = hub.wait_next_frame(last_seq, Duration::from_millis(400)) {
            last_seq = frame.seq;
            if frame.privacy_muted || frame.jpeg.is_empty() {
                continue;
            }
            // Gently cap browser preview at ~20 fps so UI stays silky with negligible CPU
            if last_sent.elapsed() < Duration::from_millis(48) {
                continue;
            }
            last_sent = Instant::now();
            let part = format!(
                "--pulselinkframe\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                frame.jpeg.len()
            );
            if stream.write_all(part.as_bytes()).is_err()
                || stream.write_all(&frame.jpeg).is_err()
                || stream.write_all(b"\r\n").is_err()
            {
                break;
            }
        }
    }
}

fn handle_client(mut stream: TcpStream, state: Arc<SharedState>) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
    let mut rx_buf = Vec::with_capacity(4096);

    loop {
        let Some((method, raw_path, body, keep_alive)) =
            read_http_request(&mut stream, &mut rx_buf)
        else {
            return;
        };
        let (path, query) = raw_path.split_once('?').unwrap_or((&raw_path, ""));

        let ok = match (method.as_str(), path) {
            ("GET", "/stream/cam") => {
                serve_obs_cam_stream(stream, state);
                return;
            }
            ("GET", "/api/cam/preview") => {
                serve_mjpeg_preview(stream);
                return;
            }
            ("GET", "/") | ("GET", "/index.html") => {
                state.mark_ui_active();
                send(
                    &mut stream,
                    "200 OK",
                    "text/html; charset=utf-8",
                    UI_HTML,
                    false,
                    keep_alive,
                )
            }
            ("GET", "/i18n/th.json") => send(
                &mut stream,
                "200 OK",
                "application/json",
                I18N_TH,
                false,
                keep_alive,
            ),
            ("GET", "/i18n/en.json") => send(
                &mut stream,
                "200 OK",
                "application/json",
                I18N_EN,
                false,
                keep_alive,
            ),
            ("GET", "/fonts/sarabun.css") => send(
                &mut stream,
                "200 OK",
                "text/css",
                FONT_CSS,
                true,
                keep_alive,
            ),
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
                    send(&mut stream, "200 OK", "font/woff2", b, true, keep_alive)
                } else {
                    send(
                        &mut stream,
                        "404 Not Found",
                        "text/plain",
                        b"Not Found",
                        false,
                        keep_alive,
                    )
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
                    send(&mut stream, "200 OK", "image/png", &bytes, true, keep_alive)
                } else {
                    send(
                        &mut stream,
                        "404 Not Found",
                        "text/plain",
                        b"No Icon",
                        false,
                        keep_alive,
                    )
                }
            }
            ("GET", "/api/state") => {
                state.mark_ui_active();
                let eff_ip = state.effective_target_ip();
                let comp = state.companion.lock().unwrap().clone();
                let cfg_clone = state.config.lock().unwrap().clone();
                let obs_wifi = state.obs_peer_is_wifi.load(Ordering::Relaxed);
                let eff_fec = cfg_clone.effective_fec(&comp.detected_link_type, obs_wifi);
                let resp = StateResponse {
                    version: APP_VERSION.to_string(),
                    streaming: state.streaming.load(Ordering::Relaxed),
                    mic_test: state.mic_test_enabled.load(Ordering::Relaxed),
                    mic_gate_open: state.mic_gate_open.load(Ordering::Relaxed),
                    capture_mode: state.capture_mode_text.lock().unwrap().clone(),
                    obs_peer: state.obs_peer_text.lock().unwrap().clone(),
                    obs_peer_is_wifi: obs_wifi,
                    effective_target_ip: eff_ip,
                    effective_fec: eff_fec,
                    auto_profile_game: state.auto_profile_game.lock().unwrap().clone(),
                    last_error: state.last_error.lock().unwrap().clone(),
                    game_packets: state.game_packets_sent.load(Ordering::Relaxed),
                    chat_packets: state.chat_packets_sent.load(Ordering::Relaxed),
                    music_packets: state.music_packets_sent.load(Ordering::Relaxed),
                    mic_packets: state.mic_packets_sent.load(Ordering::Relaxed),
                    return_packets: state.return_packets_recv.load(Ordering::Relaxed),
                    return_active: state.return_active.load(Ordering::Relaxed),
                    cam_dropped_frames: state.cam_dropped_frames.load(Ordering::Relaxed),
                    game_peak: SharedState::get_f32(&state.game_peak_bits),
                    chat_peak: SharedState::get_f32(&state.chat_peak_bits),
                    music_peak: SharedState::get_f32(&state.music_peak_bits),
                    mic_peak: SharedState::get_f32(&state.mic_peak_bits),
                    return_peak: SharedState::get_f32(&state.return_peak_bits),
                    mic_input_db: SharedState::get_f32(&state.mic_input_db_bits),
                    mic_comp_gr_db: SharedState::get_f32(&state.mic_comp_gr_bits),
                    duck_gain: SharedState::get_f32(&state.duck_gain_bits),
                    companion: comp,
                    update_info: state.update_info.lock().unwrap().clone(),
                    config: cfg_clone,
                    apps: state.apps.lock().unwrap().clone(),
                    running_exes: state.running_exes.lock().unwrap().clone(),
                    mics: state.mics.lock().unwrap().clone(),
                    cameras: state.cameras.lock().unwrap().clone(),
                    camera_status: state.camera_status.lock().unwrap().clone(),
                };
                let json = serde_json::to_vec(&resp).unwrap_or_else(|_| b"{}".to_vec());
                send(
                    &mut stream,
                    "200 OK",
                    "application/json",
                    &json,
                    false,
                    keep_alive,
                )
            }
            ("POST", "/api/stream") => {
                if let Ok(r) = serde_json::from_str::<StreamReq>(&body) {
                    state.streaming.store(r.streaming, Ordering::Relaxed);
                    state.config_dirty.store(true, Ordering::Relaxed);
                    state.bump_config_version();
                }
                send(
                    &mut stream,
                    "200 OK",
                    "application/json",
                    b"{\"ok\":true}",
                    false,
                    keep_alive,
                )
            }
            ("POST", "/api/mic_test") => {
                if let Ok(r) = serde_json::from_str::<MicTestReq>(&body) {
                    state.mic_test_enabled.store(r.enabled, Ordering::Relaxed);
                }
                send(
                    &mut stream,
                    "200 OK",
                    "application/json",
                    b"{\"ok\":true}",
                    false,
                    keep_alive,
                )
            }
            ("POST", "/api/voice_preset") => {
                let mut save_result = Err("Invalid voice preset request".to_string());
                if let Ok(r) = serde_json::from_str::<VoicePresetReq>(&body) {
                    let mut cfg = state.config.lock().unwrap();
                    cfg.mic_dsp.apply_voice_preset(&r.preset);
                    save_result = cfg.save_into_active_profile();
                    state.sync_hot_atomics_from_cfg(&cfg);
                    state.config_dirty.store(true, Ordering::Relaxed);
                }
                send_save_result(&mut stream, save_result, keep_alive)
            }
            ("POST", "/api/cue_test") => {
                state.trigger_cue(CueKind::MicUnmuted);
                send(
                    &mut stream,
                    "200 OK",
                    "application/json",
                    b"{\"ok\":true}",
                    false,
                    keep_alive,
                )
            }
            ("POST", "/api/camera/open_settings") => {
                camera::open_windows_camera_settings();
                send(
                    &mut stream,
                    "200 OK",
                    "application/json",
                    b"{\"ok\":true}",
                    false,
                    keep_alive,
                )
            }
            ("POST", "/api/config") => {
                let mut save_result = Err("Invalid config request".to_string());
                if let Ok(p) = serde_json::from_str::<ConfigPatch>(&body) {
                    let mut cue_to_play: Option<CueKind> = None;
                    let mut wake_cam = false;
                    {
                        let mut cfg = state.config.lock().unwrap();
                        if let Some(v) = p.lang {
                            cfg.lang = v;
                        }
                        if let Some(v) = p.volume_unit {
                            cfg.volume_unit = v;
                        }
                        if let Some(v) = p.advanced_mode {
                            cfg.advanced_mode = v;
                        }
                        if let Some(v) = p.target_ip {
                            cfg.target_ip = v;
                        }
                        if let Some(v) = p.game_port {
                            cfg.game_port = v;
                        }
                        if let Some(v) = p.chat_port {
                            cfg.chat_port = v;
                        }
                        if let Some(v) = p.music_port {
                            cfg.music_port = v;
                        }
                        if let Some(v) = p.mic_port {
                            cfg.mic_port = v;
                        }
                        if let Some(v) = p.return_port {
                            cfg.return_port = v;
                        }
                        if let Some(v) = p.fec_enabled {
                            cfg.fec_enabled = v;
                        }
                        if let Some(v) = p.network_mode {
                            cfg.network_mode = v;
                        }
                        if let Some(v) = p.frame_ms {
                            cfg.frame_ms = v;
                        }
                        if let Some(v) = p.obs_auto_standby {
                            cfg.obs_auto_standby = v;
                        }
                        if let Some(v) = p.dtx_silence_skip {
                            cfg.dtx_silence_skip = v;
                        }
                        if let Some(v) = p.auto_start {
                            cfg.auto_start = v;
                        }
                        if let Some(v) = p.game_muted {
                            cfg.game_muted = v;
                        }
                        if let Some(v) = p.chat_muted {
                            cfg.chat_muted = v;
                        }
                        if let Some(v) = p.music_muted {
                            cfg.music_muted = v;
                        }
                        if let Some(v) = p.return_enabled {
                            cfg.return_enabled = v;
                        }
                        if let Some(v) = p.return_muted {
                            cfg.return_muted = v;
                        }
                        if let Some(v) = p.mic_muted {
                            if v != cfg.mic_muted {
                                cue_to_play = Some(if v {
                                    CueKind::MicMuted
                                } else {
                                    CueKind::MicUnmuted
                                });
                            }
                            cfg.mic_muted = v;
                        }
                        if let Some(v) = p.game_volume_pct {
                            cfg.game_volume_pct = v.clamp(0.0, 200.0);
                        }
                        if let Some(v) = p.chat_volume_pct {
                            cfg.chat_volume_pct = v.clamp(0.0, 200.0);
                        }
                        if let Some(v) = p.music_volume_pct {
                            cfg.music_volume_pct = v.clamp(0.0, 200.0);
                        }
                        if let Some(v) = p.mic_volume_pct {
                            cfg.mic_volume_pct = v.clamp(0.0, 200.0);
                        }
                        if let Some(v) = p.return_volume_pct {
                            cfg.return_volume_pct = v.clamp(0.0, 200.0);
                        }
                        if let Some(v) = p.mic_device_id {
                            cfg.mic_device_id = v;
                        }
                        if let Some(v) = p.mic_mute_hotkey_vk {
                            cfg.mic_mute_hotkey_vk = v;
                        }
                        if let Some(v) = p.mic_mute_hotkey_label {
                            cfg.mic_mute_hotkey_label = v;
                        }
                        if let Some(v) = p.mic_dsp {
                            cfg.mic_dsp = v;
                        }
                        if let Some(v) = p.ducking {
                            cfg.ducking = v;
                        }
                        if let Some(v) = p.default_profile_id {
                            cfg.default_profile_id = v;
                        }
                        if let Some(v) = p.cues {
                            cfg.cues = v;
                        }
                        if let Some(v) = p.camera {
                            if v.privacy_muted != cfg.camera.privacy_muted {
                                cue_to_play = Some(if v.privacy_muted {
                                    CueKind::CamMuted
                                } else {
                                    CueKind::CamUnmuted
                                });
                            }
                            cfg.camera = v;
                            wake_cam = true;
                        }
                        save_result = cfg.save_into_active_profile();
                        state.sync_hot_atomics_from_cfg(&cfg);
                    }
                    state.config_dirty.store(true, Ordering::Relaxed);
                    if wake_cam {
                        state.camera_dirty.store(true, Ordering::Relaxed);
                        camera::notify_camera_config_changed();
                    }
                    if let Some(kind) = cue_to_play {
                        state.trigger_cue(kind);
                    }
                }
                send_save_result(&mut stream, save_result, keep_alive)
            }
            ("POST", "/api/app_route") => {
                let mut save_result = Err("Invalid app route request".to_string());
                if let Ok(r) = serde_json::from_str::<RouteReq>(&body) {
                    let key = r.exe_name.trim().to_lowercase();
                    if !key.is_empty() {
                        let mut cfg = state.config.lock().unwrap();
                        if r.route == AppRoute::Game {
                            cfg.app_routes.remove(&key);
                        } else {
                            cfg.app_routes.insert(key, r.route);
                        }
                        save_result = cfg.save_into_active_profile();
                        state.bump_config_version();
                        state.config_dirty.store(true, Ordering::Relaxed);
                    }
                }
                send_save_result(&mut stream, save_result, keep_alive)
            }
            ("POST", "/api/app_vol") => {
                let mut save_result = Err("Invalid app volume request".to_string());
                if let Ok(r) = serde_json::from_str::<AppVolReq>(&body) {
                    let key = r.exe_name.trim().to_lowercase();
                    if !key.is_empty() {
                        let mut cfg = state.config.lock().unwrap();
                        cfg.app_volumes_pct
                            .insert(key, r.volume_pct.clamp(0.0, 200.0));
                        save_result = cfg.save_into_active_profile();
                        state.bump_config_version();
                        state.config_dirty.store(true, Ordering::Relaxed);
                    }
                }
                send_save_result(&mut stream, save_result, keep_alive)
            }
            ("POST", "/api/profile") => {
                let mut save_result = Err("Invalid profile request".to_string());
                if let Ok(r) = serde_json::from_str::<ProfileReq>(&body) {
                    let mut cfg = state.config.lock().unwrap();
                    save_result = cfg.apply_profile(&r.id).and_then(|applied| {
                        if applied {
                            Ok(())
                        } else {
                            Err("Profile not found".to_string())
                        }
                    });
                    state.sync_hot_atomics_from_cfg(&cfg);
                    state.config_dirty.store(true, Ordering::Relaxed);
                }
                send_save_result(&mut stream, save_result, keep_alive)
            }
            ("POST", "/api/profile/create") => {
                let mut save_result = Err("Invalid profile request".to_string());
                if let Ok(r) = serde_json::from_str::<CreateProfileReq>(&body) {
                    let mut cfg = state.config.lock().unwrap();
                    save_result = cfg.create_profile(&r.name).map(|_| ());
                    state.sync_hot_atomics_from_cfg(&cfg);
                    state.config_dirty.store(true, Ordering::Relaxed);
                }
                send_save_result(&mut stream, save_result, keep_alive)
            }
            ("POST", "/api/profile/rename") => {
                let mut save_result = Err("Invalid profile request".to_string());
                if let Ok(r) = serde_json::from_str::<RenameProfileReq>(&body) {
                    let mut cfg = state.config.lock().unwrap();
                    save_result = cfg.rename_profile(&r.id, &r.name).and_then(|renamed| {
                        if renamed {
                            Ok(())
                        } else {
                            Err("Profile not found or name is empty".to_string())
                        }
                    });
                    state.bump_config_version();
                }
                send_save_result(&mut stream, save_result, keep_alive)
            }
            ("POST", "/api/profile/delete") => {
                let mut save_result = Err("Invalid profile request".to_string());
                if let Ok(r) = serde_json::from_str::<ProfileReq>(&body) {
                    let mut cfg = state.config.lock().unwrap();
                    save_result = cfg.delete_profile(&r.id).and_then(|deleted| {
                        if deleted {
                            Ok(())
                        } else {
                            Err("Profile could not be deleted".to_string())
                        }
                    });
                    state.sync_hot_atomics_from_cfg(&cfg);
                    state.config_dirty.store(true, Ordering::Relaxed);
                }
                send_save_result(&mut stream, save_result, keep_alive)
            }
            ("POST", "/api/game_rule/add") => {
                let mut save_result = Err("Invalid game rule request".to_string());
                if let Ok(r) = serde_json::from_str::<GameRuleAddReq>(&body) {
                    let mut cfg = state.config.lock().unwrap();
                    save_result =
                        cfg.upsert_game_rule(&r.exe_name, &r.profile_id)
                            .and_then(|saved| {
                                if saved {
                                    Ok(())
                                } else {
                                    Err("Game rule or profile is invalid".to_string())
                                }
                            });
                    state.sync_hot_atomics_from_cfg(&cfg);
                }
                send_save_result(&mut stream, save_result, keep_alive)
            }
            ("POST", "/api/game_rule/remove") => {
                let mut save_result = Err("Invalid game rule request".to_string());
                if let Ok(r) = serde_json::from_str::<GameRuleRemoveReq>(&body) {
                    let mut cfg = state.config.lock().unwrap();
                    save_result = cfg.remove_game_rule(&r.exe_name);
                    state.sync_hot_atomics_from_cfg(&cfg);
                }
                send_save_result(&mut stream, save_result, keep_alive)
            }
            ("POST", "/api/sunshine_restart") => {
                companion::restart_sunshine_service();
                send(
                    &mut stream,
                    "200 OK",
                    "application/json",
                    b"{\"ok\":true}",
                    false,
                    keep_alive,
                )
            }
            ("POST", "/api/check_update") => {
                updater::check_for_updates_async(state.clone());
                send(
                    &mut stream,
                    "200 OK",
                    "application/json",
                    b"{\"ok\":true}",
                    false,
                    keep_alive,
                )
            }
            ("POST", "/api/install_update") => {
                updater::download_and_install_update_async(state.clone());
                send(
                    &mut stream,
                    "200 OK",
                    "application/json",
                    b"{\"ok\":true}",
                    false,
                    keep_alive,
                )
            }
            _ => send(
                &mut stream,
                "404 Not Found",
                "text/plain",
                b"Not Found",
                false,
                keep_alive,
            ),
        };

        if !ok || !keep_alive {
            return;
        }
    }
}

fn send(
    stream: &mut TcpStream,
    status: &str,
    ct: &str,
    body: &[u8],
    cache: bool,
    keep_alive: bool,
) -> bool {
    let cc = if cache {
        "public, max-age=86400"
    } else {
        "no-store"
    };
    let conn = if keep_alive {
        "keep-alive\r\nKeep-Alive: timeout=15"
    } else {
        "close"
    };
    let hdr = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nCache-Control: {cc}\r\nConnection: {conn}\r\n\r\n",
        body.len()
    );
    stream.write_all(hdr.as_bytes()).is_ok() && stream.write_all(body).is_ok()
}

fn send_save_result(stream: &mut TcpStream, result: Result<(), String>, keep_alive: bool) -> bool {
    match result {
        Ok(()) => send(
            stream,
            "200 OK",
            "application/json",
            b"{\"ok\":true,\"saved\":true}",
            false,
            keep_alive,
        ),
        Err(error) => {
            let body =
                serde_json::json!({ "ok": false, "saved": false, "error": error }).to_string();
            send(
                stream,
                "500 Internal Server Error",
                "application/json",
                body.as_bytes(),
                false,
                keep_alive,
            )
        }
    }
}
