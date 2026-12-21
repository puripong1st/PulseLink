//! Zero-Allocation Lock-Free Telemetry, Test Tone Trigger & Active Network Diagnostics for PulseLink OBS Plugin.

use pulselink_proto::{
    decode_discovery_beacon, decode_pong, encode_discovery_beacon_v2, encode_hello_with_flags,
    DEFAULT_CHAT_PORT, DEFAULT_DISCOVERY_PORT, DEFAULT_GAME_PORT, DEFAULT_MIC_PORT,
    DEFAULT_MUSIC_PORT, DEFAULT_RETURN_PORT, DEFAULT_WEB_PORT, HELLO_FLAG_WIFI,
};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{
    AtomicBool, AtomicI64, AtomicU16, AtomicU32, AtomicU64, AtomicUsize, Ordering,
};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::NetworkManagement::IpHelper::{GetBestInterface, GetIfEntry, MIB_IFROW};
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
    GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
};

const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
const IF_TYPE_IEEE80211: u32 = 71;

/// Pure-Win32 zero-spawn detection of whether this Streaming OBS PC is on Wi-Fi or wired LAN.
pub fn detect_obs_link_type() -> &'static str {
    unsafe {
        let mut if_idx = 0u32;
        if GetBestInterface(0x0808_0808, &mut if_idx) == 0 {
            let mut row: MIB_IFROW = std::mem::zeroed();
            row.dwIndex = if_idx;
            if GetIfEntry(&mut row) == 0 {
                return match row.dwType {
                    IF_TYPE_IEEE80211 => "wifi",
                    IF_TYPE_ETHERNET_CSMACD => "lan",
                    _ => "unknown",
                };
            }
        }
    }
    "unknown"
}

static OBS_IS_WIFI_CACHE: AtomicBool = AtomicBool::new(false);
static OBS_LINK_LAST_CHECK_MS: AtomicU64 = AtomicU64::new(0);

/// Cached check (refreshes at most every 30s -> 0% CPU in hot paths).
pub fn is_obs_on_wifi() -> bool {
    let now = uptime_ms();
    let last = OBS_LINK_LAST_CHECK_MS.load(Ordering::Relaxed);
    if last == 0 || now.saturating_sub(last) >= 30_000 {
        OBS_LINK_LAST_CHECK_MS.store(now.max(1), Ordering::Relaxed);
        let wifi = detect_obs_link_type() == "wifi";
        OBS_IS_WIFI_CACHE.store(wifi, Ordering::Relaxed);
        return wifi;
    }
    OBS_IS_WIFI_CACHE.load(Ordering::Relaxed)
}

pub const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

static BOOT_INSTANT: OnceLock<Instant> = OnceLock::new();
static NEXT_SOURCE_ID: AtomicU64 = AtomicU64::new(1);

#[inline]
pub fn uptime_ms() -> u64 {
    BOOT_INSTANT.get_or_init(Instant::now).elapsed().as_millis() as u64
}

#[inline]
pub fn next_source_id() -> u64 {
    NEXT_SOURCE_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct DiscoveredSender {
    pub ip: String,
    pub hostname: String,
    pub game_port: u16,
    pub chat_port: u16,
    pub music_port: u16,
    pub mic_port: u16,
    pub return_port: u16,
    pub web_port: u16,
    pub link_type: String,
    pub last_seen_ms: u64,
}

static DISCOVERED_SENDER: OnceLock<Mutex<DiscoveredSender>> = OnceLock::new();

fn sender_slot() -> &'static Mutex<DiscoveredSender> {
    DISCOVERED_SENDER.get_or_init(|| {
        Mutex::new(DiscoveredSender {
            ip: String::new(),
            hostname: String::new(),
            game_port: DEFAULT_GAME_PORT,
            chat_port: DEFAULT_CHAT_PORT,
            music_port: DEFAULT_MUSIC_PORT,
            mic_port: DEFAULT_MIC_PORT,
            return_port: DEFAULT_RETURN_PORT,
            web_port: DEFAULT_WEB_PORT,
            link_type: String::from("unknown"),
            last_seen_ms: 0,
        })
    })
}

#[allow(clippy::too_many_arguments)]
pub fn record_discovered_sender(
    ip: String,
    hostname: String,
    game_port: u16,
    chat_port: u16,
    music_port: u16,
    mic_port: u16,
    return_port: u16,
    web_port: u16,
    link_type: String,
) {
    if let Ok(mut s) = sender_slot().lock() {
        s.ip = ip;
        s.hostname = hostname;
        if game_port >= 1024 {
            s.game_port = game_port;
        }
        if chat_port >= 1024 {
            s.chat_port = chat_port;
        }
        if music_port >= 1024 {
            s.music_port = music_port;
        }
        if mic_port >= 1024 {
            s.mic_port = mic_port;
        }
        if return_port >= 1024 {
            s.return_port = return_port;
        }
        if web_port >= 1024 {
            s.web_port = web_port;
        }
        if !link_type.is_empty() {
            s.link_type = link_type;
        }
        s.last_seen_ms = uptime_ms();
    }
}

pub fn get_discovered_sender() -> DiscoveredSender {
    sender_slot().lock().map(|s| s.clone()).unwrap_or_default()
}

/// Lock-free atomic metrics updated by each `PulseLink Audio Receiver` source thread.
pub struct AudioSourceMetrics {
    pub id: u64,
    pub obs_source_ptr: AtomicUsize,
    pub bus_preset: AtomicI64,
    pub port: AtomicU16,
    pub jitter_ms: AtomicU32,
    pub sync_offset_ms: AtomicI64,
    pub bound_ok: AtomicBool,
    pub packets_received: AtomicU64,
    pub packets_recovered: AtomicU64,
    pub packets_lost: AtomicU64,
    pub rtt_us: AtomicU32,
    pub last_pong_ms: AtomicU64,
    pub last_rx_ms: AtomicU64,
    pub test_tone_req: AtomicBool,
}

impl AudioSourceMetrics {
    pub fn new(bus_preset: i64, port: u16, jitter_ms: u32, obs_source_ptr: usize) -> Arc<Self> {
        Arc::new(Self {
            id: next_source_id(),
            obs_source_ptr: AtomicUsize::new(obs_source_ptr),
            bus_preset: AtomicI64::new(bus_preset),
            port: AtomicU16::new(port),
            jitter_ms: AtomicU32::new(jitter_ms),
            sync_offset_ms: AtomicI64::new(0),
            bound_ok: AtomicBool::new(false),
            packets_received: AtomicU64::new(0),
            packets_recovered: AtomicU64::new(0),
            packets_lost: AtomicU64::new(0),
            rtt_us: AtomicU32::new(0),
            last_pong_ms: AtomicU64::new(0),
            last_rx_ms: AtomicU64::new(0),
            test_tone_req: AtomicBool::new(false),
        })
    }
}

/// Lock-free atomic metrics updated by each `PulseLink Audio Return` OBS filter instance.
pub struct ReturnFilterMetrics {
    pub id: u64,
    pub port: AtomicU16,
    pub packets_sent: AtomicU64,
    pub active: AtomicBool,
    pub last_tx_ms: AtomicU64,
}

impl ReturnFilterMetrics {
    pub fn new(port: u16) -> Arc<Self> {
        Arc::new(Self {
            id: next_source_id(),
            port: AtomicU16::new(port),
            packets_sent: AtomicU64::new(0),
            active: AtomicBool::new(false),
            last_tx_ms: AtomicU64::new(0),
        })
    }
}

/// Lock-free atomic metrics updated by each `PulseLink Camera Receiver` source thread.
pub struct CamSourceMetrics {
    pub id: u64,
    pub visible: AtomicBool,
    pub connected: AtomicBool,
    pub width: AtomicU32,
    pub height: AtomicU32,
    pub fps_x10: AtomicU32,
    pub frames_total: AtomicU64,
}

impl CamSourceMetrics {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            id: next_source_id(),
            visible: AtomicBool::new(true),
            connected: AtomicBool::new(false),
            width: AtomicU32::new(0),
            height: AtomicU32::new(0),
            fps_x10: AtomicU32::new(0),
            frames_total: AtomicU64::new(0),
        })
    }
}

static AUDIO_REGISTRY: OnceLock<Mutex<Vec<Arc<AudioSourceMetrics>>>> = OnceLock::new();
static CAM_REGISTRY: OnceLock<Mutex<Vec<Arc<CamSourceMetrics>>>> = OnceLock::new();
static RETURN_REGISTRY: OnceLock<Mutex<Vec<Arc<ReturnFilterMetrics>>>> = OnceLock::new();

pub fn register_return_filter(m: Arc<ReturnFilterMetrics>) {
    let reg = RETURN_REGISTRY.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut list) = reg.lock() {
        list.push(m);
    }
}

pub fn unregister_return_filter(id: u64) {
    if let Some(reg) = RETURN_REGISTRY.get() {
        if let Ok(mut list) = reg.lock() {
            list.retain(|x| x.id != id);
        }
    }
}

pub fn list_audio_source_ptrs(
    target_id: Option<u64>,
) -> Vec<(u64, usize, Arc<AudioSourceMetrics>)> {
    AUDIO_REGISTRY
        .get()
        .and_then(|r| r.lock().ok())
        .map(|list| {
            list.iter()
                .filter(|m| target_id.is_none() || target_id == Some(m.id))
                .filter_map(|m| {
                    let ptr = m.obs_source_ptr.load(Ordering::Acquire);
                    if ptr != 0 {
                        Some((m.id, ptr, m.clone()))
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn register_audio_source(m: Arc<AudioSourceMetrics>) {
    let reg = AUDIO_REGISTRY.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut list) = reg.lock() {
        list.push(m);
    }
}

pub fn unregister_audio_source(id: u64) {
    if let Some(reg) = AUDIO_REGISTRY.get() {
        if let Ok(mut list) = reg.lock() {
            list.retain(|x| x.id != id);
        }
    }
}

pub fn register_cam_source(m: Arc<CamSourceMetrics>) {
    let reg = CAM_REGISTRY.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut list) = reg.lock() {
        list.push(m);
    }
}

pub fn unregister_cam_source(id: u64) {
    if let Some(reg) = CAM_REGISTRY.get() {
        if let Ok(mut list) = reg.lock() {
            list.retain(|x| x.id != id);
        }
    }
}

/// Request all (or one specific) OBS `PulseLink Audio Receiver` sources to emit a gentle 450 ms chime directly into OBS Mixer.
pub fn trigger_test_tone(target_id: Option<u64>) -> usize {
    let Some(reg) = AUDIO_REGISTRY.get() else {
        return 0;
    };
    let Ok(list) = reg.lock() else {
        return 0;
    };
    let mut count = 0usize;
    for s in list.iter() {
        if target_id.is_none() || target_id == Some(s.id) {
            s.test_tone_req.store(true, Ordering::Release);
            count += 1;
        }
    }
    count
}

#[derive(Clone, Serialize)]
pub struct AudioSourceSnapshot {
    pub id: u64,
    pub bus_name: &'static str,
    pub port: u16,
    pub jitter_ms: u32,
    pub sync_offset_ms: i64,
    pub est_latency_ms: f32,
    pub bound_ok: bool,
    pub active: bool,
    pub rtt_ms: Option<f32>,
    pub packets_received: u64,
    pub packets_recovered: u64,
    pub packets_lost: u64,
    pub loss_pct: f32,
}

#[derive(Clone, Serialize)]
pub struct CamSourceSnapshot {
    pub id: u64,
    pub visible: bool,
    pub connected: bool,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub frames_total: u64,
}

#[derive(Clone, Serialize)]
pub struct ReturnFilterSnapshot {
    pub id: u64,
    pub port: u16,
    pub active: bool,
    pub packets_sent: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SceneHealthSnapshot {
    pub moonlight_found: bool,
    pub moonlight_audio_enabled: bool,
    pub moonlight_source_name: String,
    pub pulselink_audio_count: usize,
    pub pulselink_cam_count: usize,
}

pub fn snapshot_return_filters() -> Vec<ReturnFilterSnapshot> {
    let now = uptime_ms();
    RETURN_REGISTRY
        .get()
        .and_then(|r| r.lock().ok())
        .map(|list| {
            list.iter()
                .map(|m| {
                    let last = m.last_tx_ms.load(Ordering::Relaxed);
                    let active = last > 0 && now.saturating_sub(last) < 2500;
                    ReturnFilterSnapshot {
                        id: m.id,
                        port: m.port.load(Ordering::Relaxed),
                        active,
                        packets_sent: m.packets_sent.load(Ordering::Relaxed),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn snapshot_sources() -> (Vec<AudioSourceSnapshot>, Vec<CamSourceSnapshot>) {
    let now = uptime_ms();
    let audio = AUDIO_REGISTRY
        .get()
        .and_then(|r| r.lock().ok())
        .map(|list| {
            list.iter()
                .map(|m| {
                    let rx = m.packets_received.load(Ordering::Relaxed);
                    let rec = m.packets_recovered.load(Ordering::Relaxed);
                    let lost = m.packets_lost.load(Ordering::Relaxed);
                    let denom = rx + lost;
                    let loss_pct = if denom > 0 {
                        ((lost as f64 / denom as f64) * 100.0) as f32
                    } else {
                        0.0
                    };
                    let last_rx = m.last_rx_ms.load(Ordering::Relaxed);
                    let active = last_rx > 0 && now.saturating_sub(last_rx) < 2500;
                    let last_pong = m.last_pong_ms.load(Ordering::Relaxed);
                    let rtt_us = m.rtt_us.load(Ordering::Relaxed);
                    let rtt_ms =
                        if last_pong > 0 && now.saturating_sub(last_pong) < 5000 && rtt_us > 0 {
                            Some((rtt_us as f32) / 1000.0)
                        } else {
                            None
                        };
                    let bus_name = match m.bus_preset.load(Ordering::Relaxed) {
                        0 => "Game Bus",
                        1 => "Chat Bus",
                        2 => "Gaming PC Mic",
                        4 => "Music / VOD",
                        _ => "Custom UDP",
                    };
                    let jit = m.jitter_ms.load(Ordering::Relaxed);
                    let est_latency_ms =
                        ((rtt_ms.unwrap_or(2.0) * 0.5 + jit as f32 + 10.0) * 10.0).round() / 10.0;
                    AudioSourceSnapshot {
                        id: m.id,
                        bus_name,
                        port: m.port.load(Ordering::Relaxed),
                        jitter_ms: jit,
                        sync_offset_ms: m.sync_offset_ms.load(Ordering::Relaxed),
                        est_latency_ms,
                        bound_ok: m.bound_ok.load(Ordering::Relaxed),
                        active,
                        rtt_ms,
                        packets_received: rx,
                        packets_recovered: rec,
                        packets_lost: lost,
                        loss_pct: (loss_pct * 100.0).round() / 100.0,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let cam = CAM_REGISTRY
        .get()
        .and_then(|r| r.lock().ok())
        .map(|list| {
            list.iter()
                .map(|m| CamSourceSnapshot {
                    id: m.id,
                    visible: m.visible.load(Ordering::Relaxed),
                    connected: m.connected.load(Ordering::Relaxed),
                    width: m.width.load(Ordering::Relaxed),
                    height: m.height.load(Ordering::Relaxed),
                    fps: (m.fps_x10.load(Ordering::Relaxed) as f32) / 10.0,
                    frames_total: m.frames_total.load(Ordering::Relaxed),
                })
                .collect()
        })
        .unwrap_or_default();

    (audio, cam)
}

/// Resolve the exact on-disk path of this loaded `pulselink-obs.dll` using Win32 address lookup.
pub fn current_dll_path() -> Option<PathBuf> {
    unsafe {
        let mut hmod: isize = 0;
        let ok = GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            current_dll_path as *const u16,
            &mut hmod,
        );
        if ok == 0 || hmod == 0 {
            return None;
        }
        let mut buf = [0u16; 1024];
        let len = GetModuleFileNameW(hmod, buf.as_mut_ptr(), buf.len() as u32) as usize;
        if len == 0 || len >= buf.len() {
            return None;
        }
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])))
    }
}

/// Resolve the host `obs64.exe` executable path.
pub fn host_exe_path() -> Option<PathBuf> {
    unsafe {
        let mut buf = [0u16; 1024];
        let len = GetModuleFileNameW(0, buf.as_mut_ptr(), buf.len() as u32) as usize;
        if len == 0 || len >= buf.len() {
            return None;
        }
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])))
    }
}

#[derive(Clone, Serialize)]
pub struct BusProbeResult {
    pub name: &'static str,
    pub port: u16,
    pub reachable: bool,
    pub rtt_ms: Option<f32>,
    pub source_present: bool,
    pub bound_ok: bool,
    pub loss_pct: Option<f32>,
}

#[derive(Clone, Serialize)]
pub struct DiagnosticsReport {
    pub diagnosis_code: &'static str,
    pub recommendation_th: &'static str,
    pub recommendation_en: &'static str,
    pub loss_warning_threshold_pct: f32,
    pub sender_ip: String,
    pub sender_hostname: String,
    pub discovery_ok: bool,
    pub tcp_studio_ok: bool,
    pub tcp_port: u16,
    pub tcp_rtt_ms: Option<f32>,
    pub studio_version: String,
    pub studio_link_type: String,
    pub studio_frame_ms: u32,
    pub studio_streaming: bool,
    pub buses: Vec<BusProbeResult>,
    pub dll_path: String,
    pub audio_source_count: usize,
    pub cam_source_count: usize,
}

#[derive(Clone, Deserialize, Serialize)]
struct DiagnosticHistory {
    enabled: bool,
    #[serde(default = "default_diagnostic_loss_threshold")]
    loss_warning_threshold_pct: f32,
    entries: Vec<DiagnosticHistoryEntry>,
}

#[derive(Clone, Deserialize, Serialize)]
struct DiagnosticHistoryEntry {
    checked_at_unix_secs: u64,
    diagnosis_code: String,
    tcp_studio_ok: bool,
    reachable_udp_ports: usize,
    total_udp_ports: usize,
}

static DIAGNOSTIC_HISTORY_LOCK: Mutex<()> = Mutex::new(());
static DIAGNOSTIC_HISTORY_ENABLED: OnceLock<AtomicBool> = OnceLock::new();
static DIAGNOSTIC_HISTORY_COUNT: OnceLock<AtomicUsize> = OnceLock::new();
static DIAGNOSTIC_LOSS_THRESHOLD_BITS: OnceLock<AtomicU32> = OnceLock::new();

fn default_diagnostic_loss_threshold() -> f32 {
    3.0
}

fn diagnostic_history_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|root| {
        PathBuf::from(root)
            .join("PulseLink")
            .join("diagnostics.json")
    })
}

fn read_diagnostic_history() -> DiagnosticHistory {
    let Some(path) = diagnostic_history_path() else {
        return DiagnosticHistory {
            enabled: true,
            loss_warning_threshold_pct: default_diagnostic_loss_threshold(),
            entries: Vec::new(),
        };
    };
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(DiagnosticHistory {
            enabled: true,
            loss_warning_threshold_pct: default_diagnostic_loss_threshold(),
            entries: Vec::new(),
        })
}

fn write_diagnostic_history(history: &DiagnosticHistory) -> bool {
    let Some(path) = diagnostic_history_path() else {
        return false;
    };
    let Some(parent) = path.parent() else {
        return false;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return false;
    }
    let Ok(bytes) = serde_json::to_vec_pretty(history) else {
        return false;
    };
    std::fs::write(path, bytes).is_ok()
}

pub fn diagnostic_history_enabled() -> bool {
    DIAGNOSTIC_HISTORY_ENABLED
        .get_or_init(|| AtomicBool::new(read_diagnostic_history().enabled))
        .load(Ordering::Relaxed)
}

pub fn diagnostic_history_count() -> usize {
    DIAGNOSTIC_HISTORY_COUNT
        .get_or_init(|| AtomicUsize::new(read_diagnostic_history().entries.len()))
        .load(Ordering::Relaxed)
}

pub fn diagnostic_loss_warning_threshold() -> f32 {
    f32::from_bits(
        DIAGNOSTIC_LOSS_THRESHOLD_BITS
            .get_or_init(|| {
                AtomicU32::new(
                    read_diagnostic_history()
                        .loss_warning_threshold_pct
                        .to_bits(),
                )
            })
            .load(Ordering::Relaxed),
    )
}

pub fn cycle_diagnostic_loss_warning_threshold() -> Option<f32> {
    let Ok(_guard) = DIAGNOSTIC_HISTORY_LOCK.lock() else {
        return None;
    };
    let mut history = read_diagnostic_history();
    let next = if history.loss_warning_threshold_pct == 3.0 {
        1.0
    } else if history.loss_warning_threshold_pct == 1.0 {
        5.0
    } else if history.loss_warning_threshold_pct == 5.0 {
        0.0
    } else {
        3.0
    };
    history.loss_warning_threshold_pct = next;
    if write_diagnostic_history(&history) {
        DIAGNOSTIC_LOSS_THRESHOLD_BITS
            .get_or_init(|| AtomicU32::new(next.to_bits()))
            .store(next.to_bits(), Ordering::Relaxed);
        Some(next)
    } else {
        None
    }
}

fn format_utc_timestamp(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let seconds_in_day = unix_secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    let hour = seconds_in_day / 3_600;
    let minute = (seconds_in_day % 3_600) / 60;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02} UTC")
}

pub fn diagnostic_history_text(th: bool) -> String {
    let Ok(_guard) = DIAGNOSTIC_HISTORY_LOCK.lock() else {
        return if th {
            "อ่านประวัติไม่สำเร็จ"
        } else {
            "Could not read diagnostic history."
        }
        .to_string();
    };
    let history = read_diagnostic_history();
    if history.entries.is_empty() {
        return if th {
            "ยังไม่มีประวัติการตรวจระบบ"
        } else {
            "No diagnostic checks have been saved yet."
        }
        .to_string();
    }
    let mut text = if th {
        "ประวัติตรวจระบบล่าสุด (เก็บในเครื่อง)\r\n".to_string()
    } else {
        "Recent diagnostic history (stored locally)\r\n".to_string()
    };
    for entry in history.entries.iter().rev() {
        let status = diagnosis_label(&entry.diagnosis_code, th);
        text.push_str(&format!(
            "{} | {} | TCP {} | UDP {}/{}\r\n",
            format_utc_timestamp(entry.checked_at_unix_secs),
            status,
            if entry.tcp_studio_ok { "OK" } else { "FAIL" },
            entry.reachable_udp_ports,
            entry.total_udp_ports
        ));
    }
    text
}

pub fn set_diagnostic_history_enabled(enabled: bool) -> bool {
    let Ok(_guard) = DIAGNOSTIC_HISTORY_LOCK.lock() else {
        return false;
    };
    let mut history = read_diagnostic_history();
    history.enabled = enabled;
    if !enabled {
        history.entries.clear();
    }
    let saved = write_diagnostic_history(&history);
    if saved {
        DIAGNOSTIC_HISTORY_ENABLED
            .get_or_init(|| AtomicBool::new(enabled))
            .store(enabled, Ordering::Relaxed);
        if !enabled {
            DIAGNOSTIC_HISTORY_COUNT
                .get_or_init(|| AtomicUsize::new(0))
                .store(0, Ordering::Relaxed);
        }
    }
    saved
}

pub fn clear_diagnostic_history() -> bool {
    let Ok(_guard) = DIAGNOSTIC_HISTORY_LOCK.lock() else {
        return false;
    };
    let mut history = read_diagnostic_history();
    history.entries.clear();
    let saved = write_diagnostic_history(&history);
    if saved {
        DIAGNOSTIC_HISTORY_COUNT
            .get_or_init(|| AtomicUsize::new(0))
            .store(0, Ordering::Relaxed);
    }
    saved
}

pub fn record_diagnostic_history(report: &DiagnosticsReport) {
    let Ok(_guard) = DIAGNOSTIC_HISTORY_LOCK.lock() else {
        return;
    };
    let mut history = read_diagnostic_history();
    if !diagnostic_history_enabled() || !history.enabled {
        return;
    }
    history.entries.push(DiagnosticHistoryEntry {
        checked_at_unix_secs: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        diagnosis_code: report.diagnosis_code.to_string(),
        tcp_studio_ok: report.tcp_studio_ok,
        reachable_udp_ports: report.buses.iter().filter(|bus| bus.reachable).count(),
        total_udp_ports: report.buses.len(),
    });
    if history.entries.len() > 20 {
        history.entries.drain(..history.entries.len() - 20);
    }
    if write_diagnostic_history(&history) {
        DIAGNOSTIC_HISTORY_COUNT
            .get_or_init(|| AtomicUsize::new(history.entries.len()))
            .store(history.entries.len(), Ordering::Relaxed);
    }
}

fn diagnosis_recommendation(code: &str) -> (&'static str, &'static str) {
    match code {
        "sender_offline" => (
            "ไม่พบ PulseLink Studio: ตรวจว่าเปิดอยู่ทั้งสองเครื่องและอยู่เครือข่ายเดียวกัน",
            "PulseLink Studio was not found. Check that it is running on the other PC and both PCs share a network.",
        ),
        "firewall_udp" => (
            "พบเครื่องแล้วแต่ UDP ไม่ตอบ: ตรวจ Windows Firewall และกฎพอร์ต PulseLink บน Gaming PC",
            "The PC was found but UDP did not respond. Check Windows Firewall and PulseLink UDP rules on the Gaming PC.",
        ),
        "no_sources" => (
            "เครือข่ายตอบสนอง แต่ยังไม่มี PulseLink Source ใน OBS: ใช้ Auto-Setup แล้วตรวจซ้ำ",
            "The network responded, but OBS has no PulseLink sources. Run Auto-Setup, then test again.",
        ),
        "ok" => (
            "การเชื่อมต่อหลักผ่านแล้ว หากยังไม่มีเสียง ให้ตรวจระดับเสียงและสถานะ Source ใน OBS",
            "Core connectivity passed. If audio is still missing, check source levels and source status in OBS.",
        ),
        "quality_warning" => (
            "พบ packet loss สูงกว่าเกณฑ์: ตรวจคุณภาพ Wi-Fi/สาย LAN และลองใช้สาย LAN หรือเปิด FEC",
            "Packet loss exceeded the warning threshold. Check Wi-Fi/LAN quality, try wired LAN, or enable FEC.",
        ),
        _ => (
            "เชื่อมต่อได้บางส่วน: ตรวจพอร์ตที่ไม่ผ่าน และยืนยันว่า Source ที่ใช้อยู่ถูกเปิดใน OBS",
            "Connectivity is partial. Check the failed ports and confirm the sources you use are enabled in OBS.",
        ),
    }
}

pub fn diagnosis_label(code: &str, th: bool) -> &'static str {
    match (code, th) {
        ("sender_offline", true) => "ไม่พบเครื่องส่ง",
        ("sender_offline", false) => "Sender not found",
        ("firewall_udp", true) => "UDP ไม่ตอบสนอง",
        ("firewall_udp", false) => "UDP not responding",
        ("no_sources", true) => "ยังไม่มี OBS Source",
        ("no_sources", false) => "No OBS sources",
        ("quality_warning", true) => "Packet Loss สูง",
        ("quality_warning", false) => "High packet loss",
        ("ok", true) => "เชื่อมต่อปกติ",
        ("ok", false) => "Connected",
        (_, true) => "เชื่อมต่อได้บางส่วน",
        (_, false) => "Partial connection",
    }
}

/// Active burst LAN discovery if no sender was seen in the last 6 seconds.
fn ensure_sender_discovery() -> DiscoveredSender {
    let mut cur = get_discovered_sender();
    let now = uptime_ms();
    if !cur.ip.is_empty() && cur.last_seen_ms > 0 && now.saturating_sub(cur.last_seen_ms) < 6000 {
        return cur;
    }

    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        let _ = sock.set_broadcast(true);
        let _ = sock.set_read_timeout(Some(Duration::from_millis(80)));
        let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "OBS-PC".to_string());
        let link = detect_obs_link_type();
        let beacon = encode_discovery_beacon_v2(
            "obs",
            &host,
            DEFAULT_GAME_PORT,
            DEFAULT_CHAT_PORT,
            DEFAULT_MIC_PORT,
            DEFAULT_WEB_PORT,
            DEFAULT_MUSIC_PORT,
            DEFAULT_RETURN_PORT,
            link,
        );
        let _ = sock.send_to(&beacon, ("255.255.255.255", DEFAULT_DISCOVERY_PORT));
        let _ = sock.send_to(&beacon, ("127.0.0.1", DEFAULT_DISCOVERY_PORT));
        let deadline = Instant::now() + Duration::from_millis(320);
        let mut rx = [0u8; 256];
        while Instant::now() < deadline {
            if let Ok((n, src)) = sock.recv_from(&mut rx) {
                if let Some(b) = decode_discovery_beacon(&rx[..n]) {
                    if b.role == "sender" {
                        record_discovered_sender(
                            src.ip().to_string(),
                            b.hostname,
                            b.game_port,
                            b.chat_port,
                            b.music_port,
                            b.mic_port,
                            b.return_port,
                            b.web_port,
                            b.link_type,
                        );
                        break;
                    }
                }
            }
        }
    }

    cur = get_discovered_sender();
    cur
}

pub(crate) fn probe_udp_port_rtt(ip: &str, port: u16) -> Option<f32> {
    if ip.is_empty() {
        return None;
    }
    let addr: SocketAddr = format!("{ip}:{port}").to_socket_addrs().ok()?.next()?;
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    let _ = sock.set_read_timeout(Some(Duration::from_millis(180)));

    // Try up to 2 quick non-intrusive probes (bus_id 0xFE = diagnostic ping, never hijacks live OBS peer!)
    let mut rx = [0u8; 64];
    for _ in 0..2 {
        let t0 = Instant::now();
        let ts_us = uptime_ms() * 1000;
        let flags = if is_obs_on_wifi() { HELLO_FLAG_WIFI } else { 0 };
        let pkt = encode_hello_with_flags(0xFE, flags, ts_us);
        if sock.send_to(&pkt, addr).is_err() {
            return None;
        }
        let deadline = Instant::now() + Duration::from_millis(200);
        while Instant::now() < deadline {
            match sock.recv_from(&mut rx) {
                Ok((n, _)) => {
                    if decode_pong(&rx[..n]).is_some() {
                        let rtt = (t0.elapsed().as_micros() as f32) / 1000.0;
                        return Some((rtt * 100.0).round() / 100.0);
                    }
                }
                Err(_) => break,
            }
        }
    }
    None
}

fn probe_tcp_studio(ip: &str, port: u16) -> (bool, Option<f32>, String, String, u32, bool) {
    if ip.is_empty() {
        return (false, None, String::new(), String::new(), 0, false);
    }
    let Some(addr) = format!("{ip}:{port}")
        .to_socket_addrs()
        .ok()
        .and_then(|mut it| it.next())
    else {
        return (false, None, String::new(), String::new(), 0, false);
    };
    let t0 = Instant::now();
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(600)) else {
        return (false, None, String::new(), String::new(), 0, false);
    };
    let rtt = ((t0.elapsed().as_micros() as f32) / 1000.0 * 100.0).round() / 100.0;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(300)));
    let req = format!("GET /api/state HTTP/1.1\r\nHost: {ip}:{port}\r\nConnection: close\r\n\r\n");
    if stream.write_all(req.as_bytes()).is_err() {
        return (true, Some(rtt), String::new(), String::new(), 0, false);
    }
    let mut raw = Vec::with_capacity(8192);
    let mut buf = [0u8; 2048];
    while raw.len() < 65_536 {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
            Err(_) => break,
        }
    }
    let txt = String::from_utf8_lossy(&raw);
    let body = txt.split("\r\n\r\n").nth(1).unwrap_or("");
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
        let ver = v
            .get("version")
            .or_else(|| v.get("app_version"))
            .and_then(|x| x.as_str())
            .map(|s| {
                if s.starts_with('v') {
                    s.to_string()
                } else {
                    format!("v{s}")
                }
            })
            .unwrap_or_default();
        let link = v
            .get("companion")
            .and_then(|c| c.get("detected_link_type"))
            .or_else(|| v.get("config").and_then(|c| c.get("network_mode")))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let fms = v
            .get("config")
            .and_then(|c| c.get("frame_ms"))
            .and_then(|x| x.as_u64())
            .unwrap_or(0) as u32;
        let streaming = v
            .get("streaming")
            .and_then(|x| x.as_bool())
            .unwrap_or(false);
        return (true, Some(rtt), ver, link, fms, streaming);
    }
    (true, Some(rtt), String::new(), String::new(), 0, false)
}

pub fn run_diagnostics() -> DiagnosticsReport {
    let mut sender = ensure_sender_discovery();
    // Same-PC convenience fallback: if no LAN beacon seen, probe localhost :48280 to detect local Studio!
    let mut discovery_ok = !sender.ip.is_empty();
    let probe_ip = if !sender.ip.is_empty() {
        sender.ip.clone()
    } else {
        "127.0.0.1".to_string()
    };

    let (tcp_ok, tcp_rtt_ms, studio_version, studio_link_type, studio_frame_ms, studio_streaming) =
        probe_tcp_studio(&probe_ip, sender.web_port);

    if !discovery_ok && tcp_ok {
        sender.ip = "127.0.0.1".to_string();
        if sender.hostname.is_empty() {
            sender.hostname = "This PC (Localhost)".to_string();
        }
        discovery_ok = true;
    }

    let (audio_snaps, cam_snaps) = snapshot_sources();
    let targets = [
        ("Game Bus", sender.game_port),
        ("Chat Bus", sender.chat_port),
        ("Music / VOD", sender.music_port),
        ("Gaming PC Mic", sender.mic_port),
        ("Audio Return", sender.return_port),
    ];

    let mut buses = Vec::with_capacity(5);
    let mut udp_ok_count = 0usize;

    for (name, port) in targets {
        let matched = audio_snaps.iter().find(|s| s.port == port);
        let source_present = matched.is_some();
        let bound_ok = matched.map(|s| s.bound_ok).unwrap_or(false);

        // Reuse live RTT if active source already measured a fresh pong (<5s); else run direct probe.
        let rtt = matched.and_then(|s| s.rtt_ms).or_else(|| {
            if discovery_ok {
                probe_udp_port_rtt(&sender.ip, port)
            } else {
                None
            }
        });
        let reachable = rtt.is_some() || matched.map(|s| s.active).unwrap_or(false);
        if reachable {
            udp_ok_count += 1;
        }
        buses.push(BusProbeResult {
            name,
            port,
            reachable,
            rtt_ms: rtt,
            source_present,
            bound_ok,
            loss_pct: matched.and_then(|source| {
                (source.packets_received + source.packets_lost >= 100).then_some(source.loss_pct)
            }),
        });
    }

    let loss_warning_threshold_pct = diagnostic_loss_warning_threshold();
    let excessive_loss = loss_warning_threshold_pct > 0.0
        && audio_snaps.iter().any(|source| {
            source.packets_received + source.packets_lost >= 100
                && source.loss_pct >= loss_warning_threshold_pct
        });
    let diagnosis_code = if !discovery_ok && !tcp_ok {
        "sender_offline"
    } else if tcp_ok && udp_ok_count == 0 {
        "firewall_udp"
    } else if audio_snaps.is_empty() && cam_snaps.is_empty() {
        "no_sources"
    } else if tcp_ok && udp_ok_count >= 4 && excessive_loss {
        "quality_warning"
    } else if tcp_ok && udp_ok_count >= 4 {
        "ok"
    } else {
        "partial"
    };

    let (recommendation_th, recommendation_en) = diagnosis_recommendation(diagnosis_code);

    DiagnosticsReport {
        diagnosis_code,
        recommendation_th,
        recommendation_en,
        loss_warning_threshold_pct,
        sender_ip: sender.ip,
        sender_hostname: sender.hostname,
        discovery_ok,
        tcp_studio_ok: tcp_ok,
        tcp_port: sender.web_port,
        tcp_rtt_ms,
        studio_version,
        studio_link_type,
        studio_frame_ms,
        studio_streaming,
        buses,
        dll_path: current_dll_path()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
        audio_source_count: audio_snaps.len(),
        cam_source_count: cam_snaps.len(),
    }
}

#[cfg(test)]
mod diagnostics_tests {
    use super::{diagnosis_recommendation, format_utc_timestamp};

    #[test]
    fn recommendations_cover_each_diagnosis_and_are_bilingual() {
        for code in [
            "sender_offline",
            "firewall_udp",
            "no_sources",
            "ok",
            "quality_warning",
            "partial",
        ] {
            let (th, en) = diagnosis_recommendation(code);
            assert!(!th.is_empty(), "missing Thai recommendation for {code}");
            assert!(!en.is_empty(), "missing English recommendation for {code}");
        }
        assert!(diagnosis_recommendation("ok").0.contains("ผ่านแล้ว"));
        assert!(diagnosis_recommendation("firewall_udp")
            .1
            .contains("Firewall"));
        assert!(diagnosis_recommendation("quality_warning")
            .1
            .contains("FEC"));
    }

    #[test]
    fn history_timestamp_format_is_utc_and_handles_leap_years() {
        assert_eq!(format_utc_timestamp(0), "1970-01-01 00:00 UTC");
        assert_eq!(format_utc_timestamp(951_782_400), "2000-02-29 00:00 UTC");
    }
}
