//! Native OBS Studio 30–33+ Audio & Camera Receiver Plugin for PulseLink (v2.0.2).
//!
//! 1. `PulseLink Audio Receiver` (`pulselink_audio_receiver`):
//!    - Receives 48 kHz 5/10/20 ms PCM + DTX + XOR-2 FEC across 3 independent buses (Game / Chat / Mic)
//!    - LAN Auto-Discovery (UDP 48209) + 1 Hz outbound PLKH Public Wi-Fi Firewall punch-through + Live RTT
//!
//! 2. `PulseLink Camera Receiver` (`pulselink_camera_receiver`):
//!    - Connects over TCP to Gaming PC `:48280/stream/cam` (zero extra firewall ports!)
//!    - Receives PLKC-framed zero-CPU MJPEG from Gaming PC webcam, decodes with SIMD Rust `zune-jpeg`
//!    - Supports Mirror flip, Lip-Sync offset, Privacy Mute clear, and Auto-Disconnect when hidden in OBS
//!      so the Gaming PC webcam hardware LED turns OFF automatically!
//!
//! 3. `OBS → Tools → PulseLink Settings`:
//!    - Zero-idle on-demand Diagnostics, Live Source Monitor, OBS Audio Test Tone & SHA-256 Verified Updater.

mod telemetry;
mod tools_panel;
mod updater;

use pulselink_proto::{
    decode_discovery_beacon, decode_pong, encode_discovery_beacon, encode_hello, CamFrameHeader,
    JitterFecReceiver, PacketHeader, BUS_CHAT, BUS_GAME, BUS_MIC, CAM_HEADER_SIZE,
    DEFAULT_CHAT_PORT, DEFAULT_DISCOVERY_PORT, DEFAULT_GAME_PORT, DEFAULT_MIC_PORT,
    DEFAULT_WEB_PORT, FLAG_PCM, HEADER_SIZE, SAMPLE_RATE,
};
use std::ffi::{c_char, c_void, CStr};
use std::io::{Cursor, Read, Write};
use std::mem::size_of;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU16, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use telemetry::{
    record_discovered_sender, register_audio_source, register_cam_source, unregister_audio_source,
    unregister_cam_source, uptime_ms, AudioSourceMetrics, CamSourceMetrics,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

const OBS_SOURCE_TYPE_INPUT: u32 = 0;
const OBS_SOURCE_VIDEO: u32 = 1 << 0;
const OBS_SOURCE_AUDIO: u32 = 1 << 1;
const OBS_SOURCE_ASYNC: u32 = 1 << 2;
const OBS_SOURCE_ASYNC_VIDEO: u32 = OBS_SOURCE_ASYNC | OBS_SOURCE_VIDEO;

const OBS_ICON_TYPE_AUDIO_OUTPUT: u32 = 5;
const OBS_ICON_TYPE_CAMERA: u32 = 9;

const OBS_COMBO_TYPE_LIST: i32 = 2;
const OBS_COMBO_FORMAT_INT: i32 = 1;
const OBS_TEXT_DEFAULT: i32 = 0;

const AUDIO_FORMAT_16BIT: u32 = 2;
const SPEAKERS_MONO: u32 = 1;
const SPEAKERS_STEREO: u32 = 2;
const VIDEO_FORMAT_RGBA: u32 = 6;
const LOG_INFO: i32 = 300;

#[repr(C)]
struct ObsSourceAudio {
    data: [*const u8; 8],
    frames: u32,
    speakers: u32,
    format: u32,
    samples_per_sec: u32,
    timestamp: u64,
}

#[repr(C)]
struct ObsSourceFrame {
    data: [*const u8; 8],
    linesize: [u32; 8],
    width: u32,
    height: u32,
    timestamp: u64,
    format: u32,
    color_matrix: [f32; 16],
    full_range: bool,
    max_luminance: u16,
    color_range_min: [f32; 3],
    color_range_max: [f32; 3],
    flip: bool,
    flags: u8,
    trc: u8,
    refs: i32,
    prev_frame: bool,
}

#[repr(C)]
struct ObsSourceInfo {
    id: *const c_char,
    type_: u32,
    output_flags: u32,
    get_name: Option<unsafe extern "C" fn(*mut c_void) -> *const c_char>,
    create: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void>,
    destroy: Option<unsafe extern "C" fn(*mut c_void)>,
    get_width: Option<unsafe extern "C" fn(*mut c_void) -> u32>,
    get_height: Option<unsafe extern "C" fn(*mut c_void) -> u32>,
    get_defaults: Option<unsafe extern "C" fn(*mut c_void)>,
    get_properties: Option<unsafe extern "C" fn(*mut c_void) -> *mut c_void>,
    update: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    activate: Option<unsafe extern "C" fn(*mut c_void)>,
    deactivate: Option<unsafe extern "C" fn(*mut c_void)>,
    show: Option<unsafe extern "C" fn(*mut c_void)>,
    hide: Option<unsafe extern "C" fn(*mut c_void)>,
    video_tick: Option<unsafe extern "C" fn(*mut c_void, f32)>,
    video_render: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    filter_video: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void>,
    filter_audio: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void>,
    enum_active_sources: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void)>,
    save: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    load: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    mouse_click: Option<unsafe extern "C" fn(*mut c_void, *const c_void, i32, bool, u32)>,
    mouse_move: Option<unsafe extern "C" fn(*mut c_void, *const c_void, bool)>,
    mouse_wheel: Option<unsafe extern "C" fn(*mut c_void, *const c_void, i32, i32)>,
    focus: Option<unsafe extern "C" fn(*mut c_void, bool)>,
    key_click: Option<unsafe extern "C" fn(*mut c_void, *const c_void, bool)>,
    filter_remove: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    type_data: *mut c_void,
    free_type_data: Option<unsafe extern "C" fn(*mut c_void)>,
    audio_render: Option<
        unsafe extern "C" fn(*mut c_void, *mut u64, *mut *mut f32, *mut u32, usize, *mut u32) -> bool,
    >,
    enum_all_sources: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void)>,
    transition_start: Option<unsafe extern "C" fn(*mut c_void)>,
    transition_stop: Option<unsafe extern "C" fn(*mut c_void)>,
    get_defaults2: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    get_properties2: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void>,
    audio_mix: Option<
        unsafe extern "C" fn(*mut c_void, *mut u64, *mut c_void, usize, usize, usize) -> bool,
    >,
    icon_type: u32,
    _pad_icon: u32,
}

struct ObsApi {
    obs_register_source_s: unsafe extern "C" fn(*const ObsSourceInfo, usize),
    obs_source_output_audio: unsafe extern "C" fn(*mut c_void, *const ObsSourceAudio),
    obs_source_output_video: unsafe extern "C" fn(*mut c_void, *const ObsSourceFrame),
    obs_properties_create: unsafe extern "C" fn() -> *mut c_void,
    obs_properties_add_int:
        unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, i32, i32, i32) -> *mut c_void,
    obs_properties_add_text:
        unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, i32) -> *mut c_void,
    obs_properties_add_list:
        unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, i32, i32) -> *mut c_void,
    obs_property_list_add_int: unsafe extern "C" fn(*mut c_void, *const c_char, i64) -> usize,
    obs_data_set_default_int: unsafe extern "C" fn(*mut c_void, *const c_char, i64),
    obs_data_set_default_string: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char),
    obs_data_get_int: unsafe extern "C" fn(*mut c_void, *const c_char) -> i64,
    obs_data_get_string: unsafe extern "C" fn(*mut c_void, *const c_char) -> *const c_char,
    os_gettime_ns: unsafe extern "C" fn() -> u64,
    blog: unsafe extern "C" fn(i32, *const c_char, ...),
}

unsafe impl Send for ObsApi {}
unsafe impl Sync for ObsApi {}

static OBS_API: OnceLock<ObsApi> = OnceLock::new();
static DISCOVERED_SENDER_IP: OnceLock<Mutex<String>> = OnceLock::new();
static DISCOVERED_WEB_PORT: AtomicU16 = AtomicU16::new(DEFAULT_WEB_PORT);
static DISCOVERY_STOP: AtomicBool = AtomicBool::new(false);
static mut OBS_MODULE_PTR: *mut c_void = ptr::null_mut();

unsafe fn resolve_sym<T>(hmod: isize, name: &[u8]) -> Option<T> {
    let p = GetProcAddress(hmod, name.as_ptr())?;
    Some(std::mem::transmute_copy(&p))
}

unsafe fn init_obs_api() -> bool {
    let hmod = GetModuleHandleA(b"obs.dll\0".as_ptr());
    if hmod == 0 {
        return false;
    }
    let Some(obs_register_source_s) = resolve_sym(hmod, b"obs_register_source_s\0") else { return false };
    let Some(obs_source_output_audio) = resolve_sym(hmod, b"obs_source_output_audio\0") else { return false };
    let Some(obs_source_output_video) = resolve_sym(hmod, b"obs_source_output_video\0") else { return false };
    let Some(obs_properties_create) = resolve_sym(hmod, b"obs_properties_create\0") else { return false };
    let Some(obs_properties_add_int) = resolve_sym(hmod, b"obs_properties_add_int\0") else { return false };
    let Some(obs_properties_add_text) = resolve_sym(hmod, b"obs_properties_add_text\0") else { return false };
    let Some(obs_properties_add_list) = resolve_sym(hmod, b"obs_properties_add_list\0") else { return false };
    let Some(obs_property_list_add_int) = resolve_sym(hmod, b"obs_property_list_add_int\0") else { return false };
    let Some(obs_data_set_default_int) = resolve_sym(hmod, b"obs_data_set_default_int\0") else { return false };
    let Some(obs_data_set_default_string) = resolve_sym(hmod, b"obs_data_set_default_string\0") else { return false };
    let Some(obs_data_get_int) = resolve_sym(hmod, b"obs_data_get_int\0") else { return false };
    let Some(obs_data_get_string) = resolve_sym(hmod, b"obs_data_get_string\0") else { return false };
    let Some(os_gettime_ns) = resolve_sym(hmod, b"os_gettime_ns\0") else { return false };
    let Some(blog) = resolve_sym(hmod, b"blog\0") else { return false };

    let _ = OBS_API.set(ObsApi {
        obs_register_source_s,
        obs_source_output_audio,
        obs_source_output_video,
        obs_properties_create,
        obs_properties_add_int,
        obs_properties_add_text,
        obs_properties_add_list,
        obs_property_list_add_int,
        obs_data_set_default_int,
        obs_data_set_default_string,
        obs_data_get_int,
        obs_data_get_string,
        os_gettime_ns,
        blog,
    });
    true
}

/// Background LAN Auto-Discovery thread shared across all PulseLink OBS sources.
fn start_discovery_thread() {
    let _ = DISCOVERED_SENDER_IP.set(Mutex::new(String::new()));
    thread::spawn(|| {
        let sock = UdpSocket::bind(("0.0.0.0", DEFAULT_DISCOVERY_PORT))
            .or_else(|_| UdpSocket::bind("0.0.0.0:0"));
        let Ok(sock) = sock else { return };
        let _ = sock.set_broadcast(true);
        // 1s read timeout: still wakes instantaneously (<0.05ms) when a beacon arrives,
        // while cutting idle discovery thread wakeups by 3.3x!
        let _ = sock.set_read_timeout(Some(Duration::from_millis(1000)));

        let hostname = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "OBS-PC".to_string());
        let mut last_tx = Instant::now() - Duration::from_secs(5);
        let mut rx = [0u8; 256];

        while !DISCOVERY_STOP.load(Ordering::Relaxed) {
            if last_tx.elapsed() >= Duration::from_secs(3) {
                last_tx = Instant::now();
                let beacon = encode_discovery_beacon(
                    "obs",
                    &hostname,
                    DEFAULT_GAME_PORT,
                    DEFAULT_CHAT_PORT,
                    DEFAULT_MIC_PORT,
                    DEFAULT_WEB_PORT,
                );
                let _ = sock.send_to(&beacon, ("255.255.255.255", DEFAULT_DISCOVERY_PORT));
            }

            while let Ok((n, src)) = sock.recv_from(&mut rx) {
                if let Some(b) = decode_discovery_beacon(&rx[..n]) {
                    if b.role == "sender" {
                        let ip_str = src.ip().to_string();
                        if let Some(slot) = DISCOVERED_SENDER_IP.get() {
                            if let Ok(mut ip) = slot.lock() {
                                *ip = ip_str.clone();
                            }
                        }
                        if b.web_port >= 1024 {
                            DISCOVERED_WEB_PORT.store(b.web_port, Ordering::Relaxed);
                        }
                        record_discovered_sender(
                            ip_str,
                            b.hostname,
                            b.game_port,
                            b.chat_port,
                            b.mic_port,
                            b.web_port,
                        );
                    }
                }
            }
        }
    });
}

struct ObsSourcePtr(*mut c_void);
unsafe impl Send for ObsSourcePtr {}

fn resolve_target_ip(manual: &str) -> String {
    let trimmed = manual.trim();
    if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("auto") {
        return trimmed.to_string();
    }
    if let Some(slot) = DISCOVERED_SENDER_IP.get() {
        if let Ok(ip) = slot.lock() {
            if !ip.is_empty() {
                return ip.clone();
            }
        }
    }
    String::new()
}

unsafe fn read_c_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    CStr::from_ptr(ptr).to_string_lossy().into_owned()
}

// ============================================================================
// SOURCE 1: PulseLink Audio Receiver (3-Bus Game / Chat / Mic)
// ============================================================================

struct SourceShared {
    stop: AtomicBool,
    bus_preset: AtomicI64,
    custom_port: AtomicU16,
    jitter_ms: AtomicU32,
    sender_ip: Mutex<String>,
    rebind_needed: AtomicBool,
    metrics: Arc<AudioSourceMetrics>,
}

impl SourceShared {
    fn effective_port_and_bus(&self) -> (u16, i64) {
        match self.bus_preset.load(Ordering::Relaxed) {
            0 => (DEFAULT_GAME_PORT, BUS_GAME as i64),
            1 => (DEFAULT_CHAT_PORT, BUS_CHAT as i64),
            2 => (DEFAULT_MIC_PORT, BUS_MIC as i64),
            _ => (self.custom_port.load(Ordering::Relaxed), -1),
        }
    }
}

struct ReceiverSource {
    shared: Arc<SourceShared>,
    worker: Option<JoinHandle<()>>,
}

fn bind_udp(port: u16) -> Option<UdpSocket> {
    let s = UdpSocket::bind(("0.0.0.0", port)).ok()?;
    // 100ms idle timeout: returns instantaneously (<0.05ms) when packets arrive,
    // while cutting idle CPU wakeups by 10x when Gaming PC is not streaming!
    let _ = s.set_read_timeout(Some(Duration::from_millis(100)));
    Some(s)
}

/// Synthesize a gentle 440 Hz -> 660 Hz chime (450 ms) directly into OBS Audio Mixer using `pcm_scratch` (zero alloc).
fn emit_obs_test_tone(
    api: &ObsApi,
    source_ptr: *mut c_void,
    channels: u8,
    pcm_scratch: &mut Vec<u8>,
) {
    let ch = if channels == 1 { 1usize } else { 2usize };
    let frames_per_chunk: usize = 480; // 10 ms @ 48 kHz
    let total_chunks: usize = 45; // 450 ms total
    let total_samples = frames_per_chunk * total_chunks;
    let chunk_bytes = frames_per_chunk * ch * 2;
    pcm_scratch.resize(chunk_bytes, 0);

    let mut ts_ns = unsafe { (api.os_gettime_ns)() };
    let frame_ns: u64 = 10_000_000;
    let mut phase: f32 = 0.0;

    for chunk in 0..total_chunks {
        let freq = if chunk < 20 { 440.0f32 } else { 659.25f32 };
        let step = (2.0 * std::f32::consts::PI * freq) / (SAMPLE_RATE as f32);
        let mut idx = 0usize;
        for f in 0..frames_per_chunk {
            let sample_pos = chunk * frames_per_chunk + f;
            let env = if sample_pos < 960 {
                sample_pos as f32 / 960.0
            } else if sample_pos > total_samples.saturating_sub(2400) {
                (total_samples - sample_pos) as f32 / 2400.0
            } else {
                1.0
            };
            let v = ((phase.sin() * 0.22 * env).clamp(-1.0, 1.0) * 32767.0) as i16;
            let b = v.to_le_bytes();
            for _ in 0..ch {
                pcm_scratch[idx] = b[0];
                pcm_scratch[idx + 1] = b[1];
                idx += 2;
            }
            phase += step;
            if phase > 2.0 * std::f32::consts::PI {
                phase -= 2.0 * std::f32::consts::PI;
            }
        }

        let mut data_ptrs = [ptr::null(); 8];
        data_ptrs[0] = pcm_scratch.as_ptr();
        let audio = ObsSourceAudio {
            data: data_ptrs,
            frames: frames_per_chunk as u32,
            speakers: if ch == 1 { SPEAKERS_MONO } else { SPEAKERS_STEREO },
            format: AUDIO_FORMAT_16BIT,
            samples_per_sec: SAMPLE_RATE,
            timestamp: ts_ns,
        };
        unsafe {
            (api.obs_source_output_audio)(source_ptr, &audio);
        }
        ts_ns = ts_ns.wrapping_add(frame_ns);
        thread::sleep(Duration::from_millis(8));
    }
}

fn run_receiver_thread(source_ptr: ObsSourcePtr, shared: Arc<SourceShared>) {
    let Some(api) = OBS_API.get() else { return };
    let (mut current_port, mut bus_filter) = shared.effective_port_and_bus();
    let mut jitter = JitterFecReceiver::new(shared.jitter_ms.load(Ordering::Relaxed));
    let mut sock: Option<UdpSocket> = bind_udp(current_port);
    shared.metrics.bound_ok.store(sock.is_some(), Ordering::Relaxed);
    shared.metrics.port.store(current_port, Ordering::Relaxed);
    let mut buf = [0u8; 4096];
    let mut pcm_scratch = Vec::<u8>::with_capacity(4096);
    let mut cached_hello_ip = String::new();
    let mut cached_hello_addr: Option<SocketAddr> = None;
    let mut latest_seq: u32 = 0;
    let mut audio_ts_ns: u64 = 0;
    let mut has_ts = false;
    let mut logged_active = false;
    let mut last_hello = Instant::now() - Duration::from_secs(5);

    while !shared.stop.load(Ordering::Relaxed) {
        if shared.metrics.test_tone_req.swap(false, Ordering::AcqRel) {
            let ch = if bus_filter == BUS_MIC as i64 { 1 } else { 2 };
            emit_obs_test_tone(api, source_ptr.0, ch, &mut pcm_scratch);
            has_ts = false;
        }

        if shared.rebind_needed.swap(false, Ordering::Relaxed) {
            let (new_port, new_bus) = shared.effective_port_and_bus();
            bus_filter = new_bus;
            let new_jit = shared.jitter_ms.load(Ordering::Relaxed);
            jitter.set_delay_ms(new_jit);
            shared.metrics.bus_preset.store(shared.bus_preset.load(Ordering::Relaxed), Ordering::Relaxed);
            shared.metrics.jitter_ms.store(new_jit, Ordering::Relaxed);
            if new_port != current_port || sock.is_none() {
                current_port = new_port;
                sock = bind_udp(current_port);
                shared.metrics.port.store(current_port, Ordering::Relaxed);
                shared.metrics.bound_ok.store(sock.is_some(), Ordering::Relaxed);
                jitter.reset();
                has_ts = false;
                logged_active = false;
            }
            last_hello = Instant::now() - Duration::from_secs(5);
        }

        let Some(ref s) = sock else {
            thread::sleep(Duration::from_millis(200));
            sock = bind_udp(current_port);
            shared.metrics.bound_ok.store(sock.is_some(), Ordering::Relaxed);
            continue;
        };

        if last_hello.elapsed() >= Duration::from_secs(1) {
            last_hello = Instant::now();
            let manual_ip = shared.sender_ip.lock().unwrap().clone();
            let target_ip = resolve_target_ip(&manual_ip);
            if target_ip != cached_hello_ip || cached_hello_addr.map(|a| a.port()) != Some(current_port) {
                cached_hello_ip = target_ip.clone();
                cached_hello_addr = if !target_ip.is_empty() {
                    format!("{target_ip}:{current_port}")
                        .to_socket_addrs()
                        .ok()
                        .and_then(|mut it| it.next())
                } else {
                    None
                };
            }
            if let Some(addr) = cached_hello_addr {
                let now_us = unsafe { (api.os_gettime_ns)() } / 1000;
                let sid = if bus_filter >= 0 { bus_filter as u8 } else { BUS_GAME };
                let hello = encode_hello(sid, now_us);
                let _ = s.send_to(&hello, addr);
            }
        }

        match s.recv(&mut buf) {
            Ok(n) if n >= HEADER_SIZE => {
                if let Some((_pong_bus, echoed_ts_us)) = decode_pong(&buf[..n]) {
                    let now_us = unsafe { (api.os_gettime_ns)() } / 1000;
                    let rtt_us = now_us.saturating_sub(echoed_ts_us);
                    if rtt_us > 0 && rtt_us < 5_000_000 {
                        shared.metrics.rtt_us.store(rtt_us as u32, Ordering::Relaxed);
                        shared.metrics.last_pong_ms.store(uptime_ms(), Ordering::Relaxed);
                    }
                    continue;
                }
                let Some(hdr) = PacketHeader::decode(&buf[..n]) else {
                    continue;
                };
                if bus_filter >= 0 && hdr.bus_id as i64 != bus_filter {
                    continue;
                }
                if !logged_active {
                    logged_active = true;
                    unsafe {
                        (api.blog)(
                            LOG_INFO,
                            b"[PulseLink] Audio Port %u active (Bus %u, %u Hz, %u ch)\0".as_ptr()
                                as *const c_char,
                            current_port as u32,
                            hdr.bus_id as u32,
                            hdr.sample_rate,
                            hdr.channels as u32,
                        );
                    }
                }

                let payload = &buf[HEADER_SIZE..n];
                jitter.push_packet(hdr, payload);
                if hdr.flags == FLAG_PCM {
                    latest_seq = hdr.seq;
                }
                shared.metrics.packets_received.store(jitter.packets_received, Ordering::Relaxed);
                shared.metrics.packets_recovered.store(jitter.packets_recovered, Ordering::Relaxed);
                shared.metrics.packets_lost.store(jitter.packets_lost, Ordering::Relaxed);
                shared.metrics.last_rx_ms.store(uptime_ms(), Ordering::Relaxed);

                while let Some(channels) = jitter.pop_frame_into(latest_seq, &mut pcm_scratch) {
                    let bytes_per_frame = (channels as usize) * 2;
                    if bytes_per_frame == 0 || pcm_scratch.len() < bytes_per_frame {
                        continue;
                    }
                    let frames = (pcm_scratch.len() / bytes_per_frame) as u32;
                    let frame_ns = ((frames as u64) * 1_000_000_000) / (SAMPLE_RATE as u64);
                    let now_ns = unsafe { (api.os_gettime_ns)() };

                    if !has_ts || now_ns.abs_diff(audio_ts_ns) > 45_000_000 {
                        audio_ts_ns = now_ns;
                        has_ts = true;
                    } else {
                        audio_ts_ns = audio_ts_ns.wrapping_add(frame_ns);
                    }

                    let mut data_ptrs = [ptr::null(); 8];
                    data_ptrs[0] = pcm_scratch.as_ptr();

                    let audio = ObsSourceAudio {
                        data: data_ptrs,
                        frames,
                        speakers: if channels == 1 {
                            SPEAKERS_MONO
                        } else {
                            SPEAKERS_STEREO
                        },
                        format: AUDIO_FORMAT_16BIT,
                        samples_per_sec: SAMPLE_RATE,
                        timestamp: audio_ts_ns,
                    };

                    unsafe {
                        (api.obs_source_output_audio)(source_ptr.0, &audio);
                    }
                }
            }
            _ => {}
        }
    }
}

unsafe extern "C" fn source_get_name(_type_data: *mut c_void) -> *const c_char {
    b"PulseLink Audio Receiver\0".as_ptr() as *const c_char
}

unsafe extern "C" fn source_get_defaults(settings: *mut c_void) {
    if let Some(api) = OBS_API.get() {
        (api.obs_data_set_default_int)(settings, b"bus_preset\0".as_ptr() as *const c_char, 0);
        (api.obs_data_set_default_string)(
            settings,
            b"sender_ip\0".as_ptr() as *const c_char,
            b"auto\0".as_ptr() as *const c_char,
        );
        (api.obs_data_set_default_int)(
            settings,
            b"custom_port\0".as_ptr() as *const c_char,
            DEFAULT_GAME_PORT as i64,
        );
        (api.obs_data_set_default_int)(settings, b"jitter_ms\0".as_ptr() as *const c_char, 10);
    }
}

unsafe extern "C" fn source_get_properties(_data: *mut c_void) -> *mut c_void {
    let Some(api) = OBS_API.get() else {
        return ptr::null_mut();
    };
    let props = (api.obs_properties_create)();

    let bus_list = (api.obs_properties_add_list)(
        props,
        b"bus_preset\0".as_ptr() as *const c_char,
        b"Audio Bus (Game / Chat / Mic)\0".as_ptr() as *const c_char,
        OBS_COMBO_TYPE_LIST,
        OBS_COMBO_FORMAT_INT,
    );
    (api.obs_property_list_add_int)(
        bus_list,
        b"Game Bus (UDP 48200 - Stereo)\0".as_ptr() as *const c_char,
        0,
    );
    (api.obs_property_list_add_int)(
        bus_list,
        b"Chat / Voice Bus (UDP 48201 - Stereo)\0".as_ptr() as *const c_char,
        1,
    );
    (api.obs_property_list_add_int)(
        bus_list,
        b"Gaming PC Mic (UDP 48202 - Mono)\0".as_ptr() as *const c_char,
        2,
    );
    (api.obs_property_list_add_int)(
        bus_list,
        b"Custom UDP Port\0".as_ptr() as *const c_char,
        3,
    );

    (api.obs_properties_add_text)(
        props,
        b"sender_ip\0".as_ptr() as *const c_char,
        b"Gaming PC IP ('auto' = Auto-Discover LAN, or e.g. 192.168.1.39)\0".as_ptr()
            as *const c_char,
        OBS_TEXT_DEFAULT,
    );
    (api.obs_properties_add_int)(
        props,
        b"custom_port\0".as_ptr() as *const c_char,
        b"Custom UDP Port (only if Custom selected)\0".as_ptr() as *const c_char,
        1024,
        65535,
        1,
    );
    (api.obs_properties_add_int)(
        props,
        b"jitter_ms\0".as_ptr() as *const c_char,
        b"Jitter Buffer (ms) [5=LAN, 10-15=Wi-Fi]\0".as_ptr() as *const c_char,
        5,
        50,
        5,
    );
    props
}

unsafe extern "C" fn source_create(settings: *mut c_void, source: *mut c_void) -> *mut c_void {
    let Some(api) = OBS_API.get() else {
        return ptr::null_mut();
    };
    let bus_preset = (api.obs_data_get_int)(settings, b"bus_preset\0".as_ptr() as *const c_char);
    let sender_ip = read_c_string((api.obs_data_get_string)(
        settings,
        b"sender_ip\0".as_ptr() as *const c_char,
    ));
    let custom_port = (api.obs_data_get_int)(settings, b"custom_port\0".as_ptr() as *const c_char)
        .clamp(1024, 65535) as u16;
    let jitter_ms = (api.obs_data_get_int)(settings, b"jitter_ms\0".as_ptr() as *const c_char)
        .clamp(5, 50) as u32;

    let init_port = match bus_preset {
        0 => DEFAULT_GAME_PORT,
        1 => DEFAULT_CHAT_PORT,
        2 => DEFAULT_MIC_PORT,
        _ => custom_port,
    };
    let metrics = AudioSourceMetrics::new(bus_preset, init_port, jitter_ms);
    register_audio_source(metrics.clone());

    let shared = Arc::new(SourceShared {
        stop: AtomicBool::new(false),
        bus_preset: AtomicI64::new(bus_preset),
        custom_port: AtomicU16::new(custom_port),
        jitter_ms: AtomicU32::new(jitter_ms),
        sender_ip: Mutex::new(sender_ip),
        rebind_needed: AtomicBool::new(false),
        metrics,
    });

    let sh_clone = shared.clone();
    let src_ptr = ObsSourcePtr(source);
    let worker = thread::spawn(move || run_receiver_thread(src_ptr, sh_clone));

    Box::into_raw(Box::new(ReceiverSource {
        shared,
        worker: Some(worker),
    })) as *mut c_void
}

unsafe extern "C" fn source_update(data: *mut c_void, settings: *mut c_void) {
    if data.is_null() {
        return;
    }
    let Some(api) = OBS_API.get() else { return };
    let src = &*(data as *const ReceiverSource);
    let bus_preset = (api.obs_data_get_int)(settings, b"bus_preset\0".as_ptr() as *const c_char);
    let sender_ip = read_c_string((api.obs_data_get_string)(
        settings,
        b"sender_ip\0".as_ptr() as *const c_char,
    ));
    let custom_port = (api.obs_data_get_int)(settings, b"custom_port\0".as_ptr() as *const c_char)
        .clamp(1024, 65535) as u16;
    let jitter_ms = (api.obs_data_get_int)(settings, b"jitter_ms\0".as_ptr() as *const c_char)
        .clamp(5, 50) as u32;

    src.shared.bus_preset.store(bus_preset, Ordering::Relaxed);
    src.shared.custom_port.store(custom_port, Ordering::Relaxed);
    src.shared.jitter_ms.store(jitter_ms, Ordering::Relaxed);
    if let Ok(mut ip) = src.shared.sender_ip.lock() {
        *ip = sender_ip;
    }
    src.shared.rebind_needed.store(true, Ordering::Relaxed);
}

unsafe extern "C" fn source_destroy(data: *mut c_void) {
    if data.is_null() {
        return;
    }
    let mut boxed = Box::from_raw(data as *mut ReceiverSource);
    boxed.shared.stop.store(true, Ordering::Relaxed);
    unregister_audio_source(boxed.shared.metrics.id);
    if let Some(h) = boxed.worker.take() {
        let _ = h.join();
    }
}

// ============================================================================
// SOURCE 2: PulseLink Camera Receiver (Zero-CPU MJPEG Gaming PC Webcam Bridge)
// ============================================================================

struct CamShared {
    stop: AtomicBool,
    visible: AtomicBool,
    reconnect_needed: AtomicBool,
    sender_ip: Mutex<String>,
    web_port: AtomicU16,
    metrics: Arc<CamSourceMetrics>,
}

struct CameraReceiverSource {
    shared: Arc<CamShared>,
    worker: Option<JoinHandle<()>>,
}

fn read_exact_or_stop(stream: &mut TcpStream, buf: &mut [u8], shared: &CamShared) -> bool {
    let mut off = 0usize;
    while off < buf.len() {
        if shared.stop.load(Ordering::Relaxed)
            || !shared.visible.load(Ordering::Relaxed)
            || shared.reconnect_needed.load(Ordering::Relaxed)
        {
            return false;
        }
        match stream.read(&mut buf[off..]) {
            Ok(0) => return false,
            Ok(n) => off += n,
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => return false,
        }
    }
    true
}

fn skip_http_headers(stream: &mut TcpStream, shared: &CamShared) -> bool {
    let mut win = [0u8; 4];
    let mut byte = [0u8; 1];
    let mut total = 0usize;
    while total < 4096 {
        if !read_exact_or_stop(stream, &mut byte, shared) {
            return false;
        }
        win.rotate_left(1);
        win[3] = byte[0];
        total += 1;
        if win == *b"\r\n\r\n" {
            return true;
        }
    }
    false
}

/// SIMD-friendly horizontal mirror using 4-byte pixel reversal (~10x faster than byte-loop).
fn mirror_rgba_in_place(rgba: &mut [u8], w: usize, h: usize) {
    let total_px = w.saturating_mul(h);
    let total_bytes = total_px.saturating_mul(4);
    if w <= 1 || rgba.len() < total_bytes {
        return;
    }
    // SAFETY: `[u8; 4]` has alignment 1 and size 4, identical layout to 4 contiguous `u8`s.
    let pixels = unsafe { std::slice::from_raw_parts_mut(rgba.as_mut_ptr() as *mut [u8; 4], total_px) };
    for row in pixels.chunks_exact_mut(w) {
        row.reverse();
    }
}

fn run_camera_receiver_thread(source_ptr: ObsSourcePtr, shared: Arc<CamShared>) {
    let Some(api) = OBS_API.get() else { return };
    let mut hdr_buf = [0u8; CAM_HEADER_SIZE];
    let mut jpeg_buf = Vec::<u8>::with_capacity(262_144);
    // Single reusable RGBA frame buffer -> ZERO per-frame heap allocation (saves 220-500 MB/s churn!)
    let mut rgba_buf = Vec::<u8>::new();

    while !shared.stop.load(Ordering::Relaxed) {
        shared.reconnect_needed.store(false, Ordering::Relaxed);

        if !shared.visible.load(Ordering::Relaxed) {
            unsafe {
                (api.obs_source_output_video)(source_ptr.0, ptr::null());
            }
            thread::sleep(Duration::from_millis(80));
            continue;
        }

        let manual_ip = shared.sender_ip.lock().unwrap().clone();
        let target_ip = resolve_target_ip(&manual_ip);
        if target_ip.is_empty() {
            thread::sleep(Duration::from_millis(400));
            continue;
        }

        let cfg_port = shared.web_port.load(Ordering::Relaxed);
        let port = if cfg_port == DEFAULT_WEB_PORT {
            DISCOVERED_WEB_PORT.load(Ordering::Relaxed)
        } else {
            cfg_port
        };

        let addr_str = format!("{target_ip}:{port}");
        let Ok(mut addrs) = addr_str.to_socket_addrs() else {
            thread::sleep(Duration::from_millis(700));
            continue;
        };
        let Some(sock_addr): Option<SocketAddr> = addrs.next() else {
            thread::sleep(Duration::from_millis(700));
            continue;
        };

        let Ok(mut stream) = TcpStream::connect_timeout(&sock_addr, Duration::from_millis(1200))
        else {
            thread::sleep(Duration::from_millis(800));
            continue;
        };
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));

        let req = format!(
            "GET /stream/cam HTTP/1.1\r\nHost: {target_ip}:{port}\r\nConnection: close\r\n\r\n"
        );
        if stream.write_all(req.as_bytes()).is_err() || !skip_http_headers(&mut stream, &shared) {
            thread::sleep(Duration::from_millis(500));
            continue;
        }

        unsafe {
            (api.blog)(
                LOG_INFO,
                b"[PulseLink] Camera Receiver connected to Gaming PC port %u\0".as_ptr()
                    as *const c_char,
                port as u32,
            );
        }
        shared.metrics.connected.store(true, Ordering::Relaxed);
        let mut fps_win_start = Instant::now();
        let mut fps_win_frames: u32 = 0;

        while !shared.stop.load(Ordering::Relaxed)
            && shared.visible.load(Ordering::Relaxed)
            && !shared.reconnect_needed.load(Ordering::Relaxed)
        {
            if !read_exact_or_stop(&mut stream, &mut hdr_buf, &shared) {
                break;
            }
            let Some(hdr) = CamFrameHeader::decode(&hdr_buf) else {
                break;
            };
            let len = hdr.payload_len as usize;
            if len > 8 * 1024 * 1024 {
                break;
            }
            if hdr.is_privacy_muted() || len == 0 {
                if hdr.is_privacy_muted() {
                    unsafe {
                        (api.obs_source_output_video)(source_ptr.0, ptr::null());
                    }
                }
                continue;
            }

            jpeg_buf.resize(len, 0);
            if !read_exact_or_stop(&mut stream, &mut jpeg_buf, &shared) {
                break;
            }

            let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
            let mut dec = JpegDecoder::new_with_options(Cursor::new(&jpeg_buf[..]), opts);
            if dec.decode_headers().is_err() {
                continue;
            }
            let Some((w, h)) = dec.dimensions() else {
                continue;
            };
            let needed = w.saturating_mul(h).saturating_mul(4);
            if w == 0 || h == 0 || needed == 0 || needed > 36 * 1024 * 1024 {
                continue;
            }
            if rgba_buf.len() < needed {
                rgba_buf.resize(needed, 0);
            }
            if dec.decode_into(&mut rgba_buf[..needed]).is_err() {
                continue;
            }

            if hdr.is_mirrored() {
                mirror_rgba_in_place(&mut rgba_buf[..needed], w, h);
            }

            let now_ns = unsafe { (api.os_gettime_ns)() };
            let offset_ns = (hdr.sync_offset_ms as i64) * 1_000_000;
            let ts_ns = if offset_ns >= 0 {
                now_ns.saturating_add(offset_ns as u64)
            } else {
                now_ns.saturating_sub((-offset_ns) as u64)
            };

            let mut data_ptrs = [ptr::null(); 8];
            data_ptrs[0] = rgba_buf.as_ptr();
            let mut linesizes = [0u32; 8];
            linesizes[0] = (w * 4) as u32;

            let frame = ObsSourceFrame {
                data: data_ptrs,
                linesize: linesizes,
                width: w as u32,
                height: h as u32,
                timestamp: ts_ns,
                format: VIDEO_FORMAT_RGBA,
                color_matrix: [0.0; 16],
                full_range: true,
                max_luminance: 0,
                color_range_min: [0.0; 3],
                color_range_max: [1.0; 3],
                flip: false,
                flags: 0,
                trc: 0,
                refs: 0,
                prev_frame: false,
            };

            unsafe {
                (api.obs_source_output_video)(source_ptr.0, &frame);
            }

            shared.metrics.width.store(w as u32, Ordering::Relaxed);
            shared.metrics.height.store(h as u32, Ordering::Relaxed);
            shared.metrics.frames_total.fetch_add(1, Ordering::Relaxed);
            fps_win_frames += 1;
            let dt = fps_win_start.elapsed().as_secs_f32();
            if dt >= 1.0 {
                let fps_x10 = ((fps_win_frames as f32 / dt) * 10.0).round() as u32;
                shared.metrics.fps_x10.store(fps_x10, Ordering::Relaxed);
                fps_win_frames = 0;
                fps_win_start = Instant::now();
            }
        }

        // Drop TCP stream immediately -> Gaming PC drops CamViewerGuard -> webcam LED turns OFF!
        drop(stream);
        shared.metrics.connected.store(false, Ordering::Relaxed);
        shared.metrics.fps_x10.store(0, Ordering::Relaxed);
        unsafe {
            (api.obs_source_output_video)(source_ptr.0, ptr::null());
        }
        if !shared.stop.load(Ordering::Relaxed) && shared.visible.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(500));
        }
    }
}

unsafe extern "C" fn cam_get_name(_type_data: *mut c_void) -> *const c_char {
    b"PulseLink Camera Receiver\0".as_ptr() as *const c_char
}

unsafe extern "C" fn cam_get_defaults(settings: *mut c_void) {
    if let Some(api) = OBS_API.get() {
        (api.obs_data_set_default_string)(
            settings,
            b"sender_ip\0".as_ptr() as *const c_char,
            b"auto\0".as_ptr() as *const c_char,
        );
        (api.obs_data_set_default_int)(
            settings,
            b"web_port\0".as_ptr() as *const c_char,
            DEFAULT_WEB_PORT as i64,
        );
    }
}

unsafe extern "C" fn cam_get_properties(_data: *mut c_void) -> *mut c_void {
    let Some(api) = OBS_API.get() else {
        return ptr::null_mut();
    };
    let props = (api.obs_properties_create)();
    (api.obs_properties_add_text)(
        props,
        b"sender_ip\0".as_ptr() as *const c_char,
        b"Gaming PC IP ('auto' = Auto-Discover LAN)\0".as_ptr() as *const c_char,
        OBS_TEXT_DEFAULT,
    );
    (api.obs_properties_add_int)(
        props,
        b"web_port\0".as_ptr() as *const c_char,
        b"PulseLink Studio Port (Default 48280)\0".as_ptr() as *const c_char,
        1024,
        65535,
        1,
    );
    props
}

unsafe extern "C" fn cam_create(settings: *mut c_void, source: *mut c_void) -> *mut c_void {
    let Some(api) = OBS_API.get() else {
        return ptr::null_mut();
    };
    let sender_ip = read_c_string((api.obs_data_get_string)(
        settings,
        b"sender_ip\0".as_ptr() as *const c_char,
    ));
    let web_port = (api.obs_data_get_int)(settings, b"web_port\0".as_ptr() as *const c_char)
        .clamp(1024, 65535) as u16;

    let metrics = CamSourceMetrics::new();
    register_cam_source(metrics.clone());

    let shared = Arc::new(CamShared {
        stop: AtomicBool::new(false),
        visible: AtomicBool::new(true),
        reconnect_needed: AtomicBool::new(false),
        sender_ip: Mutex::new(sender_ip),
        web_port: AtomicU16::new(web_port),
        metrics,
    });

    let sh_clone = shared.clone();
    let src_ptr = ObsSourcePtr(source);
    let worker = thread::spawn(move || run_camera_receiver_thread(src_ptr, sh_clone));

    Box::into_raw(Box::new(CameraReceiverSource {
        shared,
        worker: Some(worker),
    })) as *mut c_void
}

unsafe extern "C" fn cam_update(data: *mut c_void, settings: *mut c_void) {
    if data.is_null() {
        return;
    }
    let Some(api) = OBS_API.get() else { return };
    let src = &*(data as *const CameraReceiverSource);
    let sender_ip = read_c_string((api.obs_data_get_string)(
        settings,
        b"sender_ip\0".as_ptr() as *const c_char,
    ));
    let web_port = (api.obs_data_get_int)(settings, b"web_port\0".as_ptr() as *const c_char)
        .clamp(1024, 65535) as u16;

    if let Ok(mut ip) = src.shared.sender_ip.lock() {
        *ip = sender_ip;
    }
    src.shared.web_port.store(web_port, Ordering::Relaxed);
    src.shared.reconnect_needed.store(true, Ordering::Relaxed);
}

unsafe extern "C" fn cam_show(data: *mut c_void) {
    if !data.is_null() {
        let src = &*(data as *const CameraReceiverSource);
        src.shared.visible.store(true, Ordering::Relaxed);
        src.shared.metrics.visible.store(true, Ordering::Relaxed);
    }
}

unsafe extern "C" fn cam_hide(data: *mut c_void) {
    if !data.is_null() {
        let src = &*(data as *const CameraReceiverSource);
        src.shared.visible.store(false, Ordering::Relaxed);
        src.shared.metrics.visible.store(false, Ordering::Relaxed);
    }
}

unsafe extern "C" fn cam_destroy(data: *mut c_void) {
    if data.is_null() {
        return;
    }
    let mut boxed = Box::from_raw(data as *mut CameraReceiverSource);
    boxed.shared.stop.store(true, Ordering::Relaxed);
    unregister_cam_source(boxed.shared.metrics.id);
    if let Some(h) = boxed.worker.take() {
        let _ = h.join();
    }
}

// ============================================================================
// OBS FRONTEND TOOLS MENU INTEGRATION (ABI-safe Pure-C Dynamic Lookup)
// ============================================================================

type ObsFrontendCb = unsafe extern "C" fn(*mut c_void);
type ObsFrontendAddToolsMenuItemFn =
    unsafe extern "C" fn(*const c_char, Option<ObsFrontendCb>, *mut c_void) -> *mut c_void;

unsafe extern "C" fn tools_menu_clicked(_private_data: *mut c_void) {
    tools_panel::open_panel();
}

unsafe fn register_tools_menu_item() -> bool {
    let hmod = GetModuleHandleA(b"obs-frontend-api.dll\0".as_ptr());
    if hmod == 0 {
        return false;
    }
    let Some(add_item): Option<ObsFrontendAddToolsMenuItemFn> =
        resolve_sym(hmod, b"obs_frontend_add_tools_menu_item\0")
    else {
        return false;
    };
    add_item(
        b"PulseLink Settings\0".as_ptr() as *const c_char,
        Some(tools_menu_clicked),
        ptr::null_mut(),
    );
    true
}

// ============================================================================
// OBS MODULE ENTRYPOINTS
// ============================================================================

#[no_mangle]
pub unsafe extern "C" fn obs_module_set_pointer(module: *mut c_void) {
    OBS_MODULE_PTR = module;
}

#[no_mangle]
pub extern "C" fn obs_module_ver() -> u32 {
    (31 << 24) | (0 << 16) | 0
}

#[no_mangle]
pub extern "C" fn obs_module_name() -> *const c_char {
    b"PulseLink OBS Plugin v2.0.2\0".as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn obs_module_description() -> *const c_char {
    b"Zero-lag Rust Dual-PC 3-Bus Audio, Camera Receiver & Tools Diagnostics/Updater\0"
        .as_ptr() as *const c_char
}

#[no_mangle]
pub unsafe extern "C" fn obs_module_load() -> bool {
    if !init_obs_api() {
        return false;
    }
    let Some(api) = OBS_API.get() else {
        return false;
    };

    start_discovery_thread();

    let audio_info = ObsSourceInfo {
        id: b"pulselink_audio_receiver\0".as_ptr() as *const c_char,
        type_: OBS_SOURCE_TYPE_INPUT,
        output_flags: OBS_SOURCE_AUDIO,
        get_name: Some(source_get_name),
        create: Some(source_create),
        destroy: Some(source_destroy),
        get_width: None,
        get_height: None,
        get_defaults: Some(source_get_defaults),
        get_properties: Some(source_get_properties),
        update: Some(source_update),
        activate: None,
        deactivate: None,
        show: None,
        hide: None,
        video_tick: None,
        video_render: None,
        filter_video: None,
        filter_audio: None,
        enum_active_sources: None,
        save: None,
        load: None,
        mouse_click: None,
        mouse_move: None,
        mouse_wheel: None,
        focus: None,
        key_click: None,
        filter_remove: None,
        type_data: ptr::null_mut(),
        free_type_data: None,
        audio_render: None,
        enum_all_sources: None,
        transition_start: None,
        transition_stop: None,
        get_defaults2: None,
        get_properties2: None,
        audio_mix: None,
        icon_type: OBS_ICON_TYPE_AUDIO_OUTPUT,
        _pad_icon: 0,
    };
    (api.obs_register_source_s)(&audio_info, size_of::<ObsSourceInfo>());

    let cam_info = ObsSourceInfo {
        id: b"pulselink_camera_receiver\0".as_ptr() as *const c_char,
        type_: OBS_SOURCE_TYPE_INPUT,
        output_flags: OBS_SOURCE_ASYNC_VIDEO,
        get_name: Some(cam_get_name),
        create: Some(cam_create),
        destroy: Some(cam_destroy),
        get_width: None,
        get_height: None,
        get_defaults: Some(cam_get_defaults),
        get_properties: Some(cam_get_properties),
        update: Some(cam_update),
        activate: None,
        deactivate: None,
        show: Some(cam_show),
        hide: Some(cam_hide),
        video_tick: None,
        video_render: None,
        filter_video: None,
        filter_audio: None,
        enum_active_sources: None,
        save: None,
        load: None,
        mouse_click: None,
        mouse_move: None,
        mouse_wheel: None,
        focus: None,
        key_click: None,
        filter_remove: None,
        type_data: ptr::null_mut(),
        free_type_data: None,
        audio_render: None,
        enum_all_sources: None,
        transition_start: None,
        transition_stop: None,
        get_defaults2: None,
        get_properties2: None,
        audio_mix: None,
        icon_type: OBS_ICON_TYPE_CAMERA,
        _pad_icon: 0,
    };
    (api.obs_register_source_s)(&cam_info, size_of::<ObsSourceInfo>());

    let tools_ok = register_tools_menu_item();

    (api.blog)(
        LOG_INFO,
        if tools_ok {
            b"[PulseLink] v2.0.2 Native Rust OBS Audio + Camera Receiver + Tools Menu loaded\0"
                .as_ptr() as *const c_char
        } else {
            b"[PulseLink] v2.0.2 Native Rust OBS Audio + Camera Receiver loaded (no frontend tools menu)\0"
                .as_ptr() as *const c_char
        },
    );
    true
}

#[no_mangle]
pub extern "C" fn obs_module_unload() {
    DISCOVERY_STOP.store(true, Ordering::Relaxed);
    tools_panel::stop_panel_server();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http_req(port: u16, method: &str, path: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connect panel");
        let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
        let req = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
        s.write_all(req.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }

    #[test]
    fn test_mirror_rgba_and_obs_abi() {
        let mut px: Vec<u8> = vec![
            255, 0, 0, 255,   0, 255, 0, 255,
            0, 0, 255, 255,   255, 255, 255, 255,
        ];
        mirror_rgba_in_place(&mut px, 2, 2);
        assert_eq!(&px[0..8], &[0, 255, 0, 255, 255, 0, 0, 255]);
        assert_eq!(&px[8..16], &[255, 255, 255, 255, 0, 0, 255, 255]);

        assert_eq!(OBS_SOURCE_ASYNC_VIDEO, 5);
        assert_eq!(OBS_ICON_TYPE_CAMERA, 9);
        assert_eq!(VIDEO_FORMAT_RGBA, 6);
        assert!(size_of::<ObsSourceFrame>() >= 200);
        assert!(!telemetry::PLUGIN_VERSION.is_empty());
    }

    #[test]
    fn test_bcrypt_sha256_and_semver() {
        let h = updater::sha256_hex(b"abc").expect("bcrypt sha256");
        assert_eq!(
            h,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(updater::parse_semver("v2.0.2") > updater::parse_semver("v2.0.1"));
        assert!(updater::parse_semver("v2.1.0") > updater::parse_semver("v2.0.9"));
        assert_eq!(updater::parse_semver("2.0.2"), (2, 0, 2));
    }

    #[test]
    fn test_on_demand_tools_panel_and_zero_idle_shutdown() {
        let port = tools_panel::start_panel_server_headless(0).expect("start headless panel");
        assert!(tools_panel::is_panel_running());

        // 1. HTML UI loads cleanly
        let html = http_req(port, "GET", "/");
        assert!(html.starts_with("HTTP/1.1 200 OK"));
        assert!(html.contains("PulseLink OBS Settings"));

        // 2. Status JSON exposes version + source lists + update state
        let status = http_req(port, "GET", "/api/status");
        assert!(status.starts_with("HTTP/1.1 200 OK"));
        assert!(status.contains("\"plugin_version\""));
        assert!(status.contains("\"audio_sources\""));

        // 3. Test tone triggers registered mock audio source
        let m = AudioSourceMetrics::new(0, DEFAULT_GAME_PORT, 10);
        register_audio_source(m.clone());
        let tone = http_req(port, "POST", &format!("/api/test-tone?id={}", m.id));
        assert!(tone.contains("\"ok\":true"));
        assert!(m.test_tone_req.load(Ordering::Acquire));
        unregister_audio_source(m.id);

        // 4. Diagnostics endpoint returns structured JSON report
        let diag = http_req(port, "POST", "/api/diagnostics");
        assert!(diag.starts_with("HTTP/1.1 200 OK"));
        assert!(diag.contains("\"diagnosis_code\""));
        assert!(diag.contains("\"buses\""));

        // 5. Window close beacon cleanly shuts down on-demand server -> 0% idle overhead!
        let close = http_req(port, "POST", "/api/close");
        assert!(close.contains("\"ok\":true"));
        let deadline = Instant::now() + Duration::from_secs(3);
        while tools_panel::is_panel_running() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
        }
        assert!(
            !tools_panel::is_panel_running(),
            "On-demand Tools panel server must shut down cleanly after window closes"
        );
    }

    #[test]
    fn test_udp_diagnostic_rtt_probe() {
        let server = UdpSocket::bind("127.0.0.1:0").expect("bind mock sender");
        let port = server.local_addr().unwrap().port();
        let _ = server.set_read_timeout(Some(Duration::from_secs(2)));

        let handle = thread::spawn(move || {
            let mut buf = [0u8; 64];
            if let Ok((n, src)) = server.recv_from(&mut buf) {
                if let Some((bus, ts)) = pulselink_proto::decode_hello(&buf[..n]) {
                    assert_eq!(bus, 0xFE, "diagnostic probe must use non-intrusive 0xFE bus tag");
                    let pong = pulselink_proto::encode_pong(BUS_GAME, ts);
                    let _ = server.send_to(&pong, src);
                }
            }
        });

        let rtt = telemetry::probe_udp_port_rtt("127.0.0.1", port);
        let _ = handle.join();
        let ms = rtt.expect("UDP RTT probe must receive PONG");
        assert!(ms >= 0.0 && ms < 100.0, "unexpected loopback RTT: {ms} ms");
    }
}
