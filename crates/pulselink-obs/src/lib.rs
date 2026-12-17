//! Native OBS Studio 30–33+ Audio Source Plugin for PulseLink (v1.0.0).
//! - Receives 48 kHz 5 ms PCM + XOR-2 FEC across 3 independent buses (Game / Chat / Mic)
//! - LAN Auto-Discovery (UDP 48209): discovers Gaming PC automatically + announces OBS Laptop
//! - Sends 1 Hz outbound PLKH heartbeat to punch through Windows Public Wi-Fi Firewall

use pulselink_proto::{
    decode_discovery_beacon, decode_pong, encode_discovery_beacon, encode_hello, JitterFecReceiver,
    PacketHeader, BUS_CHAT, BUS_GAME, BUS_MIC, DEFAULT_CHAT_PORT, DEFAULT_DISCOVERY_PORT,
    DEFAULT_GAME_PORT, DEFAULT_MIC_PORT, DEFAULT_WEB_PORT, FLAG_PCM, HEADER_SIZE, SAMPLE_RATE,
};
use std::ffi::{c_char, c_void, CStr};
use std::mem::size_of;
use std::net::UdpSocket;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU16, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};

const OBS_SOURCE_TYPE_INPUT: u32 = 0;
const OBS_SOURCE_AUDIO: u32 = 1 << 1;
const OBS_ICON_TYPE_AUDIO_OUTPUT: u32 = 5;

const OBS_COMBO_TYPE_LIST: i32 = 2;
const OBS_COMBO_FORMAT_INT: i32 = 1;
const OBS_TEXT_DEFAULT: i32 = 0;

const AUDIO_FORMAT_16BIT: u32 = 2;
const SPEAKERS_MONO: u32 = 1;
const SPEAKERS_STEREO: u32 = 2;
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
        let _ = sock.set_read_timeout(Some(Duration::from_millis(300)));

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
                        if let Some(slot) = DISCOVERED_SENDER_IP.get() {
                            if let Ok(mut ip) = slot.lock() {
                                *ip = src.ip().to_string();
                            }
                        }
                    }
                }
            }
        }
    });
}

struct SourceShared {
    stop: AtomicBool,
    bus_preset: AtomicI64,
    custom_port: AtomicU16,
    jitter_ms: AtomicU32,
    sender_ip: Mutex<String>,
    rebind_needed: AtomicBool,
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

struct ObsSourcePtr(*mut c_void);
unsafe impl Send for ObsSourcePtr {}

fn bind_udp(port: u16) -> Option<UdpSocket> {
    let s = UdpSocket::bind(("0.0.0.0", port)).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_millis(10)));
    Some(s)
}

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

fn run_receiver_thread(source_ptr: ObsSourcePtr, shared: Arc<SourceShared>) {
    let Some(api) = OBS_API.get() else { return };
    let (mut current_port, mut bus_filter) = shared.effective_port_and_bus();
    let mut jitter = JitterFecReceiver::new(shared.jitter_ms.load(Ordering::Relaxed));
    let mut sock: Option<UdpSocket> = bind_udp(current_port);
    let mut buf = [0u8; 2048];
    let mut latest_seq: u32 = 0;
    let mut audio_ts_ns: u64 = 0;
    let mut has_ts = false;
    let mut logged_active = false;
    let mut last_hello = Instant::now() - Duration::from_secs(5);

    while !shared.stop.load(Ordering::Relaxed) {
        if shared.rebind_needed.swap(false, Ordering::Relaxed) {
            let (new_port, new_bus) = shared.effective_port_and_bus();
            bus_filter = new_bus;
            jitter.set_delay_ms(shared.jitter_ms.load(Ordering::Relaxed));
            if new_port != current_port || sock.is_none() {
                current_port = new_port;
                sock = bind_udp(current_port);
                jitter.reset();
                has_ts = false;
                logged_active = false;
            }
            last_hello = Instant::now() - Duration::from_secs(5);
        }

        let Some(ref s) = sock else {
            thread::sleep(Duration::from_millis(200));
            sock = bind_udp(current_port);
            continue;
        };

        // 1 Hz outbound PLKH heartbeat -> punches Windows Public Wi-Fi Firewall automatically
        if last_hello.elapsed() >= Duration::from_secs(1) {
            last_hello = Instant::now();
            let manual_ip = shared.sender_ip.lock().unwrap().clone();
            let target_ip = resolve_target_ip(&manual_ip);
            if !target_ip.is_empty() {
                let now_us = unsafe { (api.os_gettime_ns)() } / 1000;
                let sid = if bus_filter >= 0 { bus_filter as u8 } else { BUS_GAME };
                let hello = encode_hello(sid, now_us);
                let _ = s.send_to(&hello, format!("{target_ip}:{current_port}"));
            }
        }

        match s.recv(&mut buf) {
            Ok(n) if n >= HEADER_SIZE => {
                // Handle RTT pong silently
                if decode_pong(&buf[..n]).is_some() {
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
                            b"[PulseLink] Port %u active (Bus %u, %u Hz, %u ch)\0".as_ptr()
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

                while let Some((channels, pcm_bytes)) = jitter.pop_frame(latest_seq) {
                    let bytes_per_frame = (channels as usize) * 2;
                    if bytes_per_frame == 0 || pcm_bytes.len() < bytes_per_frame {
                        continue;
                    }
                    let frames = (pcm_bytes.len() / bytes_per_frame) as u32;
                    let frame_ns = ((frames as u64) * 1_000_000_000) / (SAMPLE_RATE as u64);
                    let now_ns = unsafe { (api.os_gettime_ns)() };

                    if !has_ts || now_ns.abs_diff(audio_ts_ns) > 45_000_000 {
                        audio_ts_ns = now_ns;
                        has_ts = true;
                    } else {
                        audio_ts_ns = audio_ts_ns.wrapping_add(frame_ns);
                    }

                    let mut data_ptrs = [ptr::null(); 8];
                    data_ptrs[0] = pcm_bytes.as_ptr();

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

unsafe fn read_c_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    CStr::from_ptr(ptr).to_string_lossy().into_owned()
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

    let shared = Arc::new(SourceShared {
        stop: AtomicBool::new(false),
        bus_preset: AtomicI64::new(bus_preset),
        custom_port: AtomicU16::new(custom_port),
        jitter_ms: AtomicU32::new(jitter_ms),
        sender_ip: Mutex::new(sender_ip),
        rebind_needed: AtomicBool::new(false),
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
    if let Some(h) = boxed.worker.take() {
        let _ = h.join();
    }
}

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
    b"PulseLink OBS Plugin v1.0.0\0".as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn obs_module_description() -> *const c_char {
    b"Zero-lag Rust Dual-PC 3-Bus Audio Receiver (Game / Chat / Mic) with LAN Auto-Discovery\0"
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

    let info = ObsSourceInfo {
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

    (api.obs_register_source_s)(&info, size_of::<ObsSourceInfo>());
    (api.blog)(
        LOG_INFO,
        b"[PulseLink] v1.0.0 Native Rust OBS Audio Receiver loaded (Game/Chat/Mic + Auto-Discovery)\0"
            .as_ptr() as *const c_char,
    );
    true
}

#[no_mangle]
pub extern "C" fn obs_module_unload() {
    DISCOVERY_STOP.store(true, Ordering::Relaxed);
}
