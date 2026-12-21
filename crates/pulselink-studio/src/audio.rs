//! 3-Bus Per-App WASAPI Engine (Game / Chat / Private) + Pro Mic Engine (PTT/VAD/DSP/Mic Test)
//! + Bidirectional PLKH/PLKP Firewall Punch-Through + Auto-Ducking.

use crate::config::{AppRoute, AudioAppInfo, MicDeviceInfo, SharedState};
use crate::icons::extract_exe_icon_png;
use pulselink_dsp::{
    fader_pct_to_gain, synthesize_cue_48k, AutoDucker, CueKind, DuckTarget, MicDspProcessor,
    MicInputMode,
};
use pulselink_proto::{
    decode_hello_with_flags, encode_dtx_keepalive, encode_pcm_packet, encode_pong,
    encode_xor_parity, JitterFecReceiver, PacketHeader, BUS_CHAT, BUS_GAME, BUS_MIC, BUS_MUSIC,
    BUS_RETURN, FLAG_PCM, HEADER_SIZE, HELLO_FLAG_WIFI, MAX_FRAME_SAMPLES, SAMPLE_RATE,
};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::mem::size_of;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows::core::{implement, w, Interface, HSTRING, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, ActivateAudioInterfaceAsync, AudioSessionStateActive,
    AudioSessionStateExpired, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl,
    IAudioCaptureClient, IAudioClient, IAudioRenderClient, IAudioSessionControl2,
    IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, AUDIOCLIENT_ACTIVATION_PARAMS,
    AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
    AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, DEVICE_STATE_ACTIVE, PROCESS_LOOPBACK_MODE,
    PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
    PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
    WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
};
use windows::Win32::Media::Multimedia::WAVE_FORMAT_IEEE_FLOAT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IAgileObject,
    IAgileObject_Impl, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW,
    CreateWaitableTimerExW, OpenProcess, QueryFullProcessImageNameW, SetEvent, SetWaitableTimer,
    WaitForSingleObject, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, PROCESS_NAME_FORMAT,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

const WAVE_FORMAT_EXTENSIBLE_TAG: u16 = 0xFFFE;
const TIMER_ALL_ACCESS: u32 = 0x001F_0003;

/// Kernel High-Resolution Waitable Timer (Win10 1803+ / Win11):
/// ~0.5 ms wake precision with 0.00% CPU busy-spinning (replaces spin_loop & timeBeginPeriod!).
struct HiResTimer(Option<HANDLE>);

impl HiResTimer {
    fn new() -> Self {
        let h = unsafe {
            CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
            .ok()
        };
        Self(h)
    }

    #[inline]
    fn wait_until(&self, deadline: Instant) {
        let now = Instant::now();
        if deadline <= now {
            return;
        }
        let rem = deadline - now;
        if let Some(h) = self.0 {
            // Negative relative time in 100-ns units
            let due_100ns = -((rem.as_nanos() / 100).max(1) as i64);
            unsafe {
                if SetWaitableTimer(h, &due_100ns, 0, None, None, false).is_ok() {
                    let _ = WaitForSingleObject(h, 50);
                    return;
                }
            }
        }
        thread::sleep(rem);
    }
}

impl Drop for HiResTimer {
    fn drop(&mut self) {
        if let Some(h) = self.0 {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
    }
}

fn parse_target_addr(ip: &str, port: u16) -> Option<SocketAddr> {
    let trimmed = ip.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
        return None;
    }
    format!("{trimmed}:{port}")
        .to_socket_addrs()
        .ok()
        .and_then(|mut it| it.next())
}

struct ComGuard;
impl ComGuard {
    fn new() -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        Self
    }
}
impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

struct ProAudioGuard(Option<HANDLE>);
impl ProAudioGuard {
    fn enter() -> Self {
        unsafe {
            let mut idx = 0u32;
            let h = AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut idx).ok();
            Self(h)
        }
    }
}
impl Drop for ProAudioGuard {
    fn drop(&mut self) {
        if let Some(h) = self.0 {
            unsafe {
                let _ = AvRevertMmThreadCharacteristics(h);
            }
        }
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler, IAgileObject)]
struct ActivationHandler {
    event: HANDLE,
}

impl IAgileObject_Impl for ActivationHandler_Impl {}

impl IActivateAudioInterfaceCompletionHandler_Impl for ActivationHandler_Impl {
    fn ActivateCompleted(
        &self,
        _activateoperation: Option<&IActivateAudioInterfaceAsyncOperation>,
    ) -> windows::core::Result<()> {
        unsafe {
            let _ = SetEvent(self.event);
        }
        Ok(())
    }
}

fn build_float_wfex(channels: u16) -> WAVEFORMATEX {
    let bits: u16 = 32;
    let block_align = channels * (bits / 8);
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
        nChannels: channels,
        nSamplesPerSec: SAMPLE_RATE,
        nAvgBytesPerSec: SAMPLE_RATE * block_align as u32,
        nBlockAlign: block_align,
        wBitsPerSample: bits,
        cbSize: 0,
    }
}

#[inline]
fn is_vk_down(vk: u32) -> bool {
    if vk == 0 {
        return false;
    }
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn process_info_from_pid(pid: u32) -> Option<(String, String)> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(h);
        if ok.is_err() || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let name = full.rsplit('\\').next().unwrap_or(&full).to_string();
        if name.is_empty() {
            None
        } else {
            Some((name, full))
        }
    }
}

pub fn enumerate_audio_apps(state: &SharedState) -> Vec<AudioAppInfo> {
    let _com = ComGuard::new();
    let mut map: HashMap<String, AudioAppInfo> = HashMap::new();
    let self_pid = std::process::id();

    unsafe {
        let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return Vec::new();
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
            return Vec::new();
        };
        let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return Vec::new();
        };
        let Ok(session_enum) = mgr.GetSessionEnumerator() else {
            return Vec::new();
        };
        let count = session_enum.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(ctrl) = session_enum.GetSession(i) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let state_enum = ctrl.GetState().unwrap_or(AudioSessionStateExpired);
            if state_enum == AudioSessionStateExpired {
                continue;
            }
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            if pid == 0 || pid == self_pid {
                continue;
            }
            let Some((exe_name, exe_path)) = process_info_from_pid(pid) else {
                continue;
            };
            let key = exe_name.to_lowercase();

            // Cache real .exe icon PNG once per executable (bounded to 64 icons -> zero RAM bloat)
            let has_icon = {
                let mut cache = state.icon_cache.lock().unwrap();
                if cache.contains_key(&key) {
                    true
                } else if cache.len() < 64 {
                    if let Some(png) = extract_exe_icon_png(&exe_path) {
                        cache.insert(key.clone(), png);
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            };

            let playing = state_enum == AudioSessionStateActive;
            let entry = map.entry(key).or_insert_with(|| AudioAppInfo {
                exe_name: exe_name.clone(),
                exe_path: exe_path.clone(),
                pids: Vec::new(),
                is_playing: false,
                has_icon,
            });
            if !entry.pids.contains(&pid) {
                entry.pids.push(pid);
            }
            if playing {
                entry.is_playing = true;
            }
        }
    }

    let mut list: Vec<AudioAppInfo> = map.into_values().collect();
    list.sort_by(|a, b| {
        b.is_playing
            .cmp(&a.is_playing)
            .then_with(|| a.exe_name.to_lowercase().cmp(&b.exe_name.to_lowercase()))
    });
    list
}

pub fn enumerate_microphones() -> Vec<MicDeviceInfo> {
    let _com = ComGuard::new();
    let mut out = Vec::new();
    unsafe {
        let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return out;
        };
        let Ok(collection) = enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) else {
            return out;
        };
        let count = collection.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(dev) = collection.Item(i) else {
                continue;
            };
            let id_str = match dev.GetId() {
                Ok(pwstr) => {
                    let s = pwstr.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(pwstr.0 as *const _));
                    s
                }
                Err(_) => continue,
            };
            let name = match dev.OpenPropertyStore(STGM_READ) {
                Ok(store) => match store.GetValue(&PKEY_Device_FriendlyName) {
                    Ok(pv) => pv.to_string(),
                    Err(_) => id_str.clone(),
                },
                Err(_) => id_str.clone(),
            };
            out.push(MicDeviceInfo { id: id_str, name });
        }
    }
    out
}

fn activate_process_loopback(
    pid: u32,
    mode: PROCESS_LOOPBACK_MODE,
) -> Result<IAudioClient, String> {
    unsafe {
        let event =
            CreateEventW(None, false, false, None).map_err(|e| format!("CreateEvent: {e}"))?;
        let handler: IActivateAudioInterfaceCompletionHandler = ActivationHandler { event }.into();

        let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: pid,
                    ProcessLoopbackMode: mode,
                },
            },
        };

        #[repr(C)]
        struct RawBlobPropVariant {
            vt: u16,
            r1: u16,
            r2: u16,
            r3: u16,
            cb_size: u32,
            _pad: u32,
            p_blob_data: *mut u8,
        }

        let raw_pv = RawBlobPropVariant {
            vt: 65,
            r1: 0,
            r2: 0,
            r3: 0,
            cb_size: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
            _pad: 0,
            p_blob_data: &mut params as *mut _ as *mut u8,
        };

        let op_res = ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&raw_pv as *const RawBlobPropVariant as *const windows_core::PROPVARIANT),
            &handler,
        );

        let op = match op_res {
            Ok(op) => op,
            Err(e) => {
                let _ = CloseHandle(event);
                return Err(format!("ActivateAudioInterfaceAsync: {e}"));
            }
        };

        let wait = WaitForSingleObject(event, 3000);
        let _ = CloseHandle(event);
        if wait != WAIT_OBJECT_0 {
            return Err("ActivateAudioInterfaceAsync timeout".to_string());
        }

        let mut hr = windows::core::HRESULT(0);
        let mut unk = None;
        op.GetActivateResult(&mut hr, &mut unk)
            .map_err(|e| format!("GetActivateResult: {e}"))?;
        hr.ok().map_err(|e| format!("ProcessLoopback HR: {e}"))?;
        let unk = unk.ok_or_else(|| "Activated interface is null".to_string())?;
        unk.cast::<IAudioClient>()
            .map_err(|e| format!("Cast IAudioClient: {e}"))
    }
}

fn activate_default_render() -> Result<IAudioClient, String> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("MMDeviceEnumerator: {e}"))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| format!("DefaultRender: {e}"))?;
        device
            .Activate::<IAudioClient>(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate Render IAudioClient: {e}"))
    }
}

fn activate_mic_device(device_id: &str) -> Result<IAudioClient, String> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("MMDeviceEnumerator: {e}"))?;
        let device = if device_id.is_empty() {
            enumerator
                .GetDefaultAudioEndpoint(eCapture, eConsole)
                .map_err(|e| format!("DefaultMic: {e}"))?
        } else {
            let hstr = HSTRING::from(device_id);
            enumerator
                .GetDevice(&hstr)
                .or_else(|_| enumerator.GetDefaultAudioEndpoint(eCapture, eConsole))
                .map_err(|e| format!("GetMicDevice: {e}"))?
        };
        device
            .Activate::<IAudioClient>(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate Mic IAudioClient: {e}"))
    }
}

struct CapturedFormat {
    channels: usize,
    sample_rate: u32,
    is_float: bool,
    bits_per_sample: u16,
}

fn inspect_wfex(ptr: *const WAVEFORMATEX) -> CapturedFormat {
    unsafe {
        let w = &*ptr;
        let is_float = if w.wFormatTag == WAVE_FORMAT_IEEE_FLOAT as u16 {
            true
        } else if w.wFormatTag == WAVE_FORMAT_EXTENSIBLE_TAG && w.cbSize >= 22 {
            let ext = &*(ptr as *const WAVEFORMATEXTENSIBLE);
            ext.SubFormat.data1 == 3
        } else {
            false
        };
        CapturedFormat {
            channels: w.nChannels as usize,
            sample_rate: w.nSamplesPerSec,
            is_float,
            bits_per_sample: w.wBitsPerSample,
        }
    }
}

fn convert_to_48k_stereo(
    raw: *const u8,
    num_frames: usize,
    fmt: &CapturedFormat,
    scratch: &mut Vec<f32>,
    out: &mut Vec<f32>,
) {
    out.clear();
    if raw.is_null() || num_frames == 0 {
        return;
    }
    let ch = fmt.channels.max(1);
    let need_resample = fmt.sample_rate != SAMPLE_RATE && fmt.sample_rate != 0;
    {
        let dst: &mut Vec<f32> = if need_resample {
            scratch.clear();
            scratch.reserve(num_frames * 2);
            scratch
        } else {
            out.reserve(num_frames * 2);
            out
        };

        unsafe {
            if fmt.is_float && fmt.bits_per_sample == 32 {
                let slice = std::slice::from_raw_parts(raw as *const f32, num_frames * ch);
                for f in 0..num_frames {
                    let l = slice[f * ch];
                    let r = if ch >= 2 { slice[f * ch + 1] } else { l };
                    dst.push(l);
                    dst.push(r);
                }
            } else if !fmt.is_float && fmt.bits_per_sample == 16 {
                let slice = std::slice::from_raw_parts(raw as *const i16, num_frames * ch);
                for f in 0..num_frames {
                    let l = slice[f * ch] as f32 / 32768.0;
                    let r = if ch >= 2 {
                        slice[f * ch + 1] as f32 / 32768.0
                    } else {
                        l
                    };
                    dst.push(l);
                    dst.push(r);
                }
            } else {
                dst.resize(num_frames * 2, 0.0);
                if need_resample {
                    out.resize(num_frames * 2, 0.0);
                }
                return;
            }
        }
    }

    if !need_resample {
        return;
    }
    let ratio = fmt.sample_rate as f64 / SAMPLE_RATE as f64;
    let out_frames = ((num_frames as f64) / ratio).round().max(1.0) as usize;
    out.reserve(out_frames * 2);
    for i in 0..out_frames {
        let pos = (i as f64) * ratio;
        let idx = (pos as usize).min(num_frames - 1);
        let next = (idx + 1).min(num_frames - 1);
        let frac = (pos - idx as f64) as f32;
        out.push(scratch[idx * 2] * (1.0 - frac) + scratch[next * 2] * frac);
        out.push(scratch[idx * 2 + 1] * (1.0 - frac) + scratch[next * 2 + 1] * frac);
    }
}

struct CaptureRing {
    samples: VecDeque<f32>,
    gain: f32,
}

impl CaptureRing {
    fn new(gain: f32) -> Self {
        Self {
            samples: VecDeque::with_capacity(MAX_FRAME_SAMPLES * 2 * 4),
            gain,
        }
    }

    fn push_stereo(&mut self, data: &[f32]) {
        let max_len = MAX_FRAME_SAMPLES * 2 * 4;
        if self.samples.len() + data.len() > max_len {
            let drop_count =
                (self.samples.len() + data.len()).saturating_sub(MAX_FRAME_SAMPLES * 2 * 2);
            let actual = (drop_count & !1).min(self.samples.len());
            self.samples.drain(..actual);
        }
        self.samples.extend(data.iter().copied());
    }
}

struct CaptureWorker {
    stop: Arc<AtomicBool>,
    ring: Arc<Mutex<CaptureRing>>,
    pid: u32,
    is_exclude: bool,
    exe_key: String,
    bus: u8, // BUS_GAME, BUS_CHAT, or BUS_MUSIC
    _handle: Option<thread::JoinHandle<()>>,
}

impl CaptureWorker {
    fn stop_now(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self._handle.take() {
            let _ = h.join();
        }
    }
}

#[derive(Clone, Copy)]
enum LoopbackKind {
    ExcludePid(u32),
    IncludePid(u32),
}

fn spawn_loopback_worker(
    kind: LoopbackKind,
    exe_key: String,
    bus: u8,
    gain: f32,
    state: Arc<SharedState>,
) -> CaptureWorker {
    let stop = Arc::new(AtomicBool::new(false));
    let ring = Arc::new(Mutex::new(CaptureRing::new(gain)));
    let stop_c = stop.clone();
    let ring_c = ring.clone();

    let handle = thread::spawn(move || {
        let _com = ComGuard::new();
        let _mm = ProAudioGuard::enter();

        let (client, is_process_loopback) = match kind {
            LoopbackKind::ExcludePid(pid) => {
                match activate_process_loopback(
                    pid,
                    PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
                ) {
                    Ok(c) => (c, true),
                    Err(_) => match activate_default_render() {
                        Ok(c) => (c, false),
                        Err(_) => return,
                    },
                }
            }
            LoopbackKind::IncludePid(pid) => {
                match activate_process_loopback(
                    pid,
                    PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                ) {
                    Ok(c) => (c, true),
                    Err(_) => return,
                }
            }
        };

        let wfex_48k = build_float_wfex(2);

        unsafe {
            let mut use_event = false;
            let mut cap_fmt = CapturedFormat {
                channels: 2,
                sample_rate: SAMPLE_RATE,
                is_float: true,
                bits_per_sample: 32,
            };

            let init_ok = if is_process_loopback {
                let f1 = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK;
                if client
                    .Initialize(AUDCLNT_SHAREMODE_SHARED, f1, 200_000, 0, &wfex_48k, None)
                    .is_ok()
                {
                    use_event = true;
                    true
                } else {
                    client
                        .Initialize(
                            AUDCLNT_SHAREMODE_SHARED,
                            AUDCLNT_STREAMFLAGS_LOOPBACK,
                            200_000,
                            0,
                            &wfex_48k,
                            None,
                        )
                        .is_ok()
                }
            } else {
                // Standard Render Loopback: ALWAYS polling mode (works on 100% of Windows drivers!)
                let f_auto = AUDCLNT_STREAMFLAGS_LOOPBACK
                    | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                    | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
                if client
                    .Initialize(
                        AUDCLNT_SHAREMODE_SHARED,
                        f_auto,
                        200_000,
                        0,
                        &wfex_48k,
                        None,
                    )
                    .is_ok()
                {
                    true
                } else if let Ok(mix_ptr) = client.GetMixFormat() {
                    cap_fmt = inspect_wfex(mix_ptr);
                    let ok = client
                        .Initialize(
                            AUDCLNT_SHAREMODE_SHARED,
                            AUDCLNT_STREAMFLAGS_LOOPBACK,
                            200_000,
                            0,
                            mix_ptr,
                            None,
                        )
                        .is_ok();
                    CoTaskMemFree(Some(mix_ptr as *const _));
                    ok
                } else {
                    false
                }
            };

            if !init_ok {
                if let Ok(mut err) = state.last_error.lock() {
                    *err =
                        "WASAPI Loopback Initialize failed on active playback device".to_string();
                }
                return;
            }

            let event = if use_event {
                match CreateEventW(None, false, false, None) {
                    Ok(ev) => {
                        if client.SetEventHandle(ev).is_err() {
                            let _ = CloseHandle(ev);
                            use_event = false;
                            HANDLE(std::ptr::null_mut())
                        } else {
                            ev
                        }
                    }
                    Err(_) => {
                        use_event = false;
                        HANDLE(std::ptr::null_mut())
                    }
                }
            } else {
                HANDLE(std::ptr::null_mut())
            };

            let Ok(cap) = client.GetService::<IAudioCaptureClient>() else {
                if use_event {
                    let _ = CloseHandle(event);
                }
                return;
            };
            if client.Start().is_err() {
                if use_event {
                    let _ = CloseHandle(event);
                }
                return;
            }
            if let Ok(mut err) = state.last_error.lock() {
                err.clear();
            }

            let mut temp = Vec::<f32>::with_capacity(2048);
            let mut conv_scratch = Vec::<f32>::with_capacity(2048);

            while !stop_c.load(Ordering::Relaxed) {
                if use_event {
                    let _ = WaitForSingleObject(event, 15);
                } else {
                    thread::sleep(Duration::from_millis(5));
                }
                if stop_c.load(Ordering::Relaxed) {
                    break;
                }
                loop {
                    let pkt_len = match cap.GetNextPacketSize() {
                        Ok(n) if n > 0 => n,
                        _ => break,
                    };
                    let mut ptr: *mut u8 = std::ptr::null_mut();
                    let mut num_frames = 0u32;
                    let mut buf_flags = 0u32;
                    if cap
                        .GetBuffer(&mut ptr, &mut num_frames, &mut buf_flags, None, None)
                        .is_err()
                    {
                        break;
                    }
                    if (buf_flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || ptr.is_null() {
                        let out_frames =
                            if cap_fmt.sample_rate == SAMPLE_RATE || cap_fmt.sample_rate == 0 {
                                num_frames as usize
                            } else {
                                ((num_frames as f64) * (SAMPLE_RATE as f64)
                                    / (cap_fmt.sample_rate as f64))
                                    .round() as usize
                            };
                        temp.clear();
                        temp.resize(out_frames * 2, 0.0);
                    } else {
                        convert_to_48k_stereo(
                            ptr,
                            num_frames as usize,
                            &cap_fmt,
                            &mut conv_scratch,
                            &mut temp,
                        );
                    }
                    let _ = cap.ReleaseBuffer(num_frames);

                    if !temp.is_empty() {
                        if let Ok(mut r) = ring_c.lock() {
                            r.push_stereo(&temp);
                        }
                    }
                    if pkt_len == 0 {
                        break;
                    }
                }
            }

            let _ = client.Stop();
            if use_event {
                let _ = CloseHandle(event);
            }
        }
    });

    let (pid_tag, is_exclude) = match kind {
        LoopbackKind::ExcludePid(p) => (p, true),
        LoopbackKind::IncludePid(p) => (p, false),
    };
    CaptureWorker {
        stop,
        ring,
        pid: pid_tag,
        is_exclude,
        exe_key,
        bus,
        _handle: Some(handle),
    }
}

#[derive(PartialEq, Eq, Clone)]
enum BusTopology {
    Idle,
    ExcludeSingleGame(u32),
    PerAppRouted(Vec<(u32, String, u8)>),
}

fn compute_bus_topology(state: &SharedState) -> (BusTopology, String) {
    let cfg = state.config.lock().unwrap().clone();
    let apps = state.apps.lock().unwrap().clone();

    let mut has_split_bus = false;
    let mut blocked_pids: Vec<u32> = Vec::new();
    let mut blocked_names: Vec<String> = Vec::new();
    let mut routed: Vec<(u32, String, u8)> = Vec::new();

    for app in &apps {
        let key = app.exe_name.to_lowercase();
        let route = cfg.app_routes.get(&key).copied().unwrap_or(AppRoute::Game);
        match route {
            AppRoute::Private => {
                blocked_names.push(app.exe_name.clone());
                blocked_pids.extend(app.pids.iter().copied());
            }
            AppRoute::Chat => {
                has_split_bus = true;
                for &pid in &app.pids {
                    routed.push((pid, key.clone(), BUS_CHAT));
                }
            }
            AppRoute::Music => {
                has_split_bus = true;
                for &pid in &app.pids {
                    routed.push((pid, key.clone(), BUS_MUSIC));
                }
            }
            AppRoute::Game => {
                for &pid in &app.pids {
                    routed.push((pid, key.clone(), BUS_GAME));
                }
            }
        }
    }

    // Also check if any app has a non-100% custom volume so per-app volume works accurately
    let any_custom_vol = apps.iter().any(|a| {
        let k = a.exe_name.to_lowercase();
        cfg.app_volumes_pct
            .get(&k)
            .map(|&v| (v - 100.0).abs() > 0.2)
            .unwrap_or(false)
    });

    if !has_split_bus && !any_custom_vol && blocked_pids.is_empty() {
        // Always exclude PulseLinkStudio.exe's own PID so local headphone cues, Audio Return & Mic Test NEVER leak to OBS!
        return (
            BusTopology::ExcludeSingleGame(std::process::id()),
            "All Desktop -> Game Bus (Self-Excluded Loopback)".to_string(),
        );
    }

    routed.sort_by_key(|x| x.0);
    let desc = format!(
        "4-Bus Per-App Router ({} active streams, {} private)",
        routed.len(),
        blocked_names.len()
    );
    (BusTopology::PerAppRouted(routed), desc)
}

fn bind_udp(preferred_port: u16) -> Option<UdpSocket> {
    let s = UdpSocket::bind(("0.0.0.0", preferred_port))
        .or_else(|_| UdpSocket::bind("0.0.0.0:0"))
        .ok()?;
    let _ = s.set_nonblocking(true);
    Some(s)
}

fn poll_obs_hello_and_reply_pong(
    sock: &UdpSocket,
    bus_id: u8,
    peer: &mut Option<(SocketAddr, Instant)>,
    state: &SharedState,
) {
    let mut rx = [0u8; 32];
    while let Ok((n, src)) = sock.recv_from(&mut rx) {
        if let Some((req_bus, flags, ts_us)) = decode_hello_with_flags(&rx[..n]) {
            // Bus 0xFE = non-intrusive OBS Diagnostics RTT probe; reply PONG without redirecting live audio peer
            if req_bus != 0xFE {
                *peer = Some((src, Instant::now()));
                let peer_wifi = (flags & HELLO_FLAG_WIFI) != 0;
                if peer_wifi && !state.obs_peer_is_wifi.swap(true, Ordering::Relaxed) {
                    state.bump_config_version();
                }
            }
            let pong = encode_pong(bus_id, ts_us);
            let _ = sock.send_to(&pong, src);
        }
    }
    if let Some((_, ts)) = peer {
        if ts.elapsed() > Duration::from_secs(12) {
            *peer = None;
        }
    }
}

/// Zero-allocation UDP packet dispatch using pre-parsed SocketAddr.
#[inline]
fn send_bus_packet_cached(
    sock: &UdpSocket,
    buf: &[u8],
    manual_addr: Option<SocketAddr>,
    obs_peer: Option<(SocketAddr, Instant)>,
) -> bool {
    let mut sent = false;
    if let Some((peer_addr, _)) = obs_peer {
        if sock.send_to(buf, peer_addr).is_ok() {
            sent = true;
        }
        if let Some(m) = manual_addr {
            if m != peer_addr {
                let _ = sock.send_to(buf, m);
            }
        }
    } else if let Some(m) = manual_addr {
        if sock.send_to(buf, m).is_ok() {
            sent = true;
        }
    }
    sent
}

pub fn start_audio_engine(state: Arc<SharedState>) {
    // 1. UI & OBS-activity-gated App & Mic Scanner (true 0.000% COM overhead in Standby even with custom routes!)
    {
        let st = state.clone();
        thread::spawn(move || {
            let mut initial = true;
            let mut last_mic_scan = Instant::now() - Duration::from_secs(10);
            loop {
                let ui_active = st.is_ui_active();
                let obs_active = st.obs_audio_active.load(Ordering::Relaxed);
                let need_app_scan = initial
                    || ui_active
                    || (obs_active && {
                        let c = st.config.lock().unwrap();
                        !c.app_routes.is_empty()
                            || c.app_volumes_pct.values().any(|&v| (v - 100.0).abs() > 0.2)
                    });

                if need_app_scan {
                    let apps = enumerate_audio_apps(&st);
                    if let Ok(mut g) = st.apps.lock() {
                        *g = apps;
                    }
                }
                if initial || (ui_active && last_mic_scan.elapsed() >= Duration::from_secs(4)) {
                    last_mic_scan = Instant::now();
                    let mics = enumerate_microphones();
                    if let Ok(mut g) = st.mics.lock() {
                        *g = mics;
                    }
                }
                initial = false;
                thread::sleep(Duration::from_millis(if ui_active { 1500 } else { 4000 }));
            }
        });
    }

    // 2. Game + Chat + Music 3-Desktop-Bus Per-App Mixer & UDP+FEC Transmitter (0 extra threads!)
    {
        let st = state.clone();
        thread::spawn(move || run_desktop_buses_loop(st));
    }

    // 3. Dedicated Gaming PC Mic Engine (WASAPI Capture + DSP/RNNoise + PTT/VAD + Mic Test + UDP+FEC)
    {
        let st = state.clone();
        thread::spawn(move || run_mic_loop(st));
    }

    // 4. Local-Only Headphone Audio Cue Player (never leaks to OBS Game Bus)
    {
        let st = state.clone();
        thread::spawn(move || run_cue_player_loop(st));
    }

    // 5. Audio Return Receiver (Streaming PC OBS Alerts/TTS -> Gaming PC Headphones, on-demand WASAPI, 0% idle)
    {
        let st = state.clone();
        thread::spawn(move || run_audio_return_loop(st));
    }

    // 6. Global Hotkey Watcher (Mic Mute + Camera Privacy) + User-Defined Game Auto-Profile Switcher
    {
        let st = state.clone();
        thread::spawn(move || run_hotkey_and_game_watcher(st));
    }
}

fn enumerate_user_exes() -> Vec<String> {
    const IGNORED: &[&str] = &[
        "system",
        "registry",
        "smss.exe",
        "csrss.exe",
        "wininit.exe",
        "services.exe",
        "lsass.exe",
        "svchost.exe",
        "fontdrvhost.exe",
        "dwm.exe",
        "conhost.exe",
        "sihost.exe",
        "taskhostw.exe",
        "explorer.exe",
        "runtimebroker.exe",
        "searchhost.exe",
        "startmenuexperiencehost.exe",
        "shellexperiencehost.exe",
        "ctfmon.exe",
        "dllhost.exe",
        "audiodg.exe",
        "spoolsv.exe",
        "wmiprvse.exe",
        "searchindexer.exe",
        "msmpeng.exe",
        "securityhealthservice.exe",
        "pulselinkstudio.exe",
        "msedge.exe",
        "msedgewebview2.exe",
    ];
    let mut set = BTreeSet::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Vec::new();
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                let lower = name.to_lowercase();
                if lower.ends_with(".exe") && !IGNORED.contains(&lower.as_str()) {
                    set.insert(name);
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    set.into_iter().collect()
}

fn run_cue_player_loop(state: Arc<SharedState>) {
    let _com = ComGuard::new();
    let (lock, cv) = &*state.cue_queue;
    let mut player: Option<LocalMicMonitor> = None;

    loop {
        let next_kind = {
            let mut q = lock.lock().unwrap();
            if let Some(k) = q.pop_front() {
                Some(k)
            } else {
                let (mut q2, _) = cv.wait_timeout(q, Duration::from_secs(2)).unwrap();
                q2.pop_front()
            }
        };

        let Some(kind) = next_kind else {
            // Release WASAPI render endpoint after 2s idle (0% idle CPU)
            player = None;
            continue;
        };

        let vol_pct = state.config.lock().unwrap().cues.volume_pct;
        let samples = synthesize_cue_48k(kind, vol_pct);
        if samples.is_empty() {
            continue;
        }
        if player.is_none() {
            player = LocalMicMonitor::open();
        }
        if let Some(ref mon) = player {
            let mut offset = 0usize;
            let deadline = Instant::now() + Duration::from_millis(600);
            while offset < samples.len() && Instant::now() < deadline {
                let end = (offset + 480).min(samples.len());
                let written = mon.write_mono_as_stereo(&samples[offset..end]);
                offset += written;
                thread::sleep(Duration::from_millis(if written == 0 { 4 } else { 8 }));
            }
            // Brief tail so WASAPI finishes rendering the final samples cleanly
            thread::sleep(Duration::from_millis(45));
        }
    }
}

fn run_hotkey_and_game_watcher(state: Arc<SharedState>) {
    let mut prev_mic_hk = false;
    let mut prev_cam_hk = false;
    let mut last_mic_vk = 0u32;
    let mut last_cam_vk = 0u32;
    let mut last_proc_scan = Instant::now() - Duration::from_secs(5);
    let mut active_auto_game: Option<String> = None;

    loop {
        // 1. Lock-free atomic read of configured hotkeys (0 mutex locks in idle loop!)
        let mic_hk_vk = state.mic_mute_vk_atomic.load(Ordering::Relaxed);
        let cam_hk_vk = state.cam_privacy_vk_atomic.load(Ordering::Relaxed);

        let mic_down = is_vk_down(mic_hk_vk);
        if mic_hk_vk != last_mic_vk {
            last_mic_vk = mic_hk_vk;
            prev_mic_hk = mic_down;
        } else if mic_down && !prev_mic_hk {
            let muted = {
                let mut c = state.config.lock().unwrap();
                c.mic_muted = !c.mic_muted;
                if let Err(error) = c.save() {
                    eprintln!("[PulseLink] Failed to save settings: {error}");
                }
                state.bump_config_version();
                c.mic_muted
            };
            state.trigger_cue(if muted {
                CueKind::MicMuted
            } else {
                CueKind::MicUnmuted
            });
            prev_mic_hk = true;
        } else {
            prev_mic_hk = mic_down;
        }

        let cam_down = is_vk_down(cam_hk_vk);
        if cam_hk_vk != last_cam_vk {
            last_cam_vk = cam_hk_vk;
            prev_cam_hk = cam_down;
        } else if cam_down && !prev_cam_hk {
            let cam_muted = {
                let mut c = state.config.lock().unwrap();
                c.camera.privacy_muted = !c.camera.privacy_muted;
                if let Err(error) = c.save() {
                    eprintln!("[PulseLink] Failed to save settings: {error}");
                }
                state.bump_config_version();
                c.camera.privacy_muted
            };
            state.camera_dirty.store(true, Ordering::Relaxed);
            state.trigger_cue(if cam_muted {
                CueKind::CamMuted
            } else {
                CueKind::CamUnmuted
            });
            prev_cam_hk = true;
        } else {
            prev_cam_hk = cam_down;
        }

        // 2. Scan running processes ONLY when UI is open OR user bound game rules (0% overhead otherwise!)
        let need_proc_scan =
            state.is_ui_active() || state.has_game_rules_atomic.load(Ordering::Relaxed);
        if need_proc_scan && last_proc_scan.elapsed() >= Duration::from_millis(1600) {
            last_proc_scan = Instant::now();
            let running = enumerate_user_exes();
            let running_lower: Vec<String> = running.iter().map(|s| s.to_lowercase()).collect();
            if let Ok(mut g) = state.running_exes.lock() {
                *g = running;
            }

            let mut switched_dirty = false;
            let matched_rule = {
                let c = state.config.lock().unwrap();
                c.game_profile_rules
                    .iter()
                    .find(|r| running_lower.iter().any(|exe| exe == &r.exe_name))
                    .cloned()
            };

            match matched_rule {
                Some(rule) => {
                    if active_auto_game.as_deref() != Some(rule.exe_name.as_str()) {
                        let mut c = state.config.lock().unwrap();
                        if c.active_profile != rule.profile_id {
                            if let Err(error) = c.apply_profile(&rule.profile_id) {
                                eprintln!("[PulseLink] Failed to apply profile: {error}");
                            }
                            state.sync_hot_atomics_from_cfg(&c);
                            switched_dirty = true;
                        }
                        active_auto_game = Some(rule.exe_name.clone());
                        if let Ok(mut ag) = state.auto_profile_game.lock() {
                            *ag = rule.exe_name;
                        }
                    }
                }
                None => {
                    if active_auto_game.take().is_some() {
                        let mut c = state.config.lock().unwrap();
                        let fallback = c.default_profile_id.clone();
                        if c.active_profile != fallback {
                            if let Err(error) = c.apply_profile(&fallback) {
                                eprintln!("[PulseLink] Failed to apply profile: {error}");
                            }
                            state.sync_hot_atomics_from_cfg(&c);
                            switched_dirty = true;
                        }
                        if let Ok(mut ag) = state.auto_profile_game.lock() {
                            ag.clear();
                        }
                    }
                }
            }
            if switched_dirty {
                state.config_dirty.store(true, Ordering::Relaxed);
            }
        }

        // Sleep 150ms when no hotkeys are bound (8x fewer wakeups!), 25ms when a hotkey is active
        let sleep_ms = if mic_hk_vk == 0 && cam_hk_vk == 0 {
            150
        } else {
            25
        };
        thread::sleep(Duration::from_millis(sleep_ms));
    }
}

fn run_desktop_buses_loop(state: Arc<SharedState>) {
    let _mm = ProAudioGuard::enter();
    let timer = HiResTimer::new();

    let (mut bound_game_port, mut bound_chat_port, mut bound_music_port) = {
        let c = state.config.lock().unwrap();
        (c.game_port, c.chat_port, c.music_port)
    };
    let Some(mut game_sock) = bind_udp(bound_game_port) else {
        return;
    };
    let Some(mut chat_sock) = bind_udp(bound_chat_port) else {
        return;
    };
    let Some(mut music_sock) = bind_udp(bound_music_port) else {
        return;
    };

    let mut game_peer: Option<(SocketAddr, Instant)> = None;
    let mut chat_peer: Option<(SocketAddr, Instant)> = None;
    let mut music_peer: Option<(SocketAddr, Instant)> = None;
    let mut last_peer_label = String::new();

    let mut workers: Vec<CaptureWorker> = Vec::new();
    let mut active_topo = BusTopology::Idle;
    let mut last_topo_check = Instant::now() - Duration::from_secs(5);
    let mut ducker = AutoDucker::new();

    // Cached hot-path config refreshed ONLY when config_version changes (0 mutex locks/sec steady state!)
    let mut cached_ver = 0u64;
    let mut cached_eff_ip = String::new();
    let mut cached_game_addr: Option<SocketAddr> = None;
    let mut cached_chat_addr: Option<SocketAddr> = None;
    let mut cached_music_addr: Option<SocketAddr> = None;
    let mut cached_game_port = bound_game_port;
    let mut cached_chat_port = bound_chat_port;
    let mut cached_music_port = bound_music_port;
    let mut cached_game_muted = false;
    let mut cached_chat_muted = false;
    let mut cached_music_muted = false;
    let mut cached_game_pct = 100.0f32;
    let mut cached_chat_pct = 100.0f32;
    let mut cached_music_pct = 100.0f32;
    let mut cached_fec = false;
    let mut cached_frame_ms = 10u32;
    let mut cached_auto_standby = true;
    let mut cached_dtx = true;
    let mut cached_duck = pulselink_dsp::AutoDuckConfig::default();

    let mut game_seq: u32 = 0;
    let mut chat_seq: u32 = 0;
    let mut music_seq: u32 = 0;
    let mut game_silent_ms: u32 = 0;
    let mut chat_silent_ms: u32 = 0;
    let mut music_silent_ms: u32 = 0;
    let mut game_dtx_keepalive_ms: u32 = 0;
    let mut chat_dtx_keepalive_ms: u32 = 0;
    let mut music_dtx_keepalive_ms: u32 = 0;

    let mut game_mix = vec![0.0f32; MAX_FRAME_SAMPLES * 2];
    let mut chat_mix = vec![0.0f32; MAX_FRAME_SAMPLES * 2];
    let mut music_mix = vec![0.0f32; MAX_FRAME_SAMPLES * 2];

    let mut g_pkt = Vec::with_capacity(HEADER_SIZE + MAX_FRAME_SAMPLES * 4);
    let mut g_prev = Vec::with_capacity(MAX_FRAME_SAMPLES * 4);
    let mut g_fec = Vec::with_capacity(HEADER_SIZE + MAX_FRAME_SAMPLES * 4);

    let mut c_pkt = Vec::with_capacity(HEADER_SIZE + MAX_FRAME_SAMPLES * 4);
    let mut c_prev = Vec::with_capacity(MAX_FRAME_SAMPLES * 4);
    let mut c_fec = Vec::with_capacity(HEADER_SIZE + MAX_FRAME_SAMPLES * 4);

    let mut m_pkt = Vec::with_capacity(HEADER_SIZE + MAX_FRAME_SAMPLES * 4);
    let mut m_prev = Vec::with_capacity(MAX_FRAME_SAMPLES * 4);
    let mut m_fec = Vec::with_capacity(HEADER_SIZE + MAX_FRAME_SAMPLES * 4);

    let mut next_tick = Instant::now();
    let mut last_hello_poll = Instant::now() - Duration::from_secs(1);

    loop {
        if last_hello_poll.elapsed() >= Duration::from_millis(200) {
            last_hello_poll = Instant::now();
            poll_obs_hello_and_reply_pong(&game_sock, BUS_GAME, &mut game_peer, &state);
            poll_obs_hello_and_reply_pong(&chat_sock, BUS_CHAT, &mut chat_peer, &state);
            poll_obs_hello_and_reply_pong(&music_sock, BUS_MUSIC, &mut music_peer, &state);
        }

        let cur_ver = state.config_version.load(Ordering::Acquire);
        if cur_ver != cached_ver {
            cached_ver = cur_ver;
            cached_eff_ip = state.effective_target_ip();
            let link = state.companion.lock().unwrap().detected_link_type.clone();
            let obs_wifi = state.obs_peer_is_wifi.load(Ordering::Relaxed);
            {
                let c = state.config.lock().unwrap();
                cached_game_port = c.game_port;
                cached_chat_port = c.chat_port;
                cached_music_port = c.music_port;
                cached_game_muted = c.game_muted;
                cached_chat_muted = c.chat_muted;
                cached_music_muted = c.music_muted;
                cached_game_pct = c.game_volume_pct;
                cached_chat_pct = c.chat_volume_pct;
                cached_music_pct = c.music_volume_pct;
                cached_fec = c.effective_fec(&link, obs_wifi);
                cached_frame_ms = c.normalized_frame_ms();
                cached_auto_standby = c.obs_auto_standby;
                cached_dtx = c.dtx_silence_skip;
                cached_duck = c.ducking.clone();
            }
            cached_game_addr = parse_target_addr(&cached_eff_ip, cached_game_port);
            cached_chat_addr = parse_target_addr(&cached_eff_ip, cached_chat_port);
            cached_music_addr = parse_target_addr(&cached_eff_ip, cached_music_port);
        }

        if cached_game_port != bound_game_port {
            if let Some(s) = bind_udp(cached_game_port) {
                game_sock = s;
                bound_game_port = cached_game_port;
            }
        }
        if cached_chat_port != bound_chat_port {
            if let Some(s) = bind_udp(cached_chat_port) {
                chat_sock = s;
                bound_chat_port = cached_chat_port;
            }
        }
        if cached_music_port != bound_music_port {
            if let Some(s) = bind_udp(cached_music_port) {
                music_sock = s;
                bound_music_port = cached_music_port;
            }
        }

        let obs_connected = game_peer.is_some() || chat_peer.is_some() || music_peer.is_some();
        state
            .obs_audio_active
            .store(obs_connected, Ordering::Relaxed);

        let any_peer = game_peer.or(chat_peer).or(music_peer);
        let peer_changed = match any_peer {
            Some((addr, _)) => {
                !last_peer_label.contains(&addr.ip().to_string())
                    || !last_peer_label.starts_with("OBS Connected")
            }
            None => {
                if cached_eff_ip.is_empty() {
                    last_peer_label != "Searching LAN for OBS…"
                } else if cached_auto_standby {
                    !last_peer_label.starts_with("Standby (Waiting OBS")
                } else {
                    !last_peer_label.ends_with(&cached_eff_ip)
                        || !last_peer_label.starts_with("Auto -> ")
                }
            }
        };
        if peer_changed {
            last_peer_label = if let Some((addr, _)) = any_peer {
                format!("OBS Connected ({})", addr.ip())
            } else if cached_eff_ip.is_empty() {
                "Searching LAN for OBS…".to_string()
            } else if cached_auto_standby {
                format!("Standby (Waiting OBS • {cached_eff_ip})")
            } else {
                format!("Auto -> {cached_eff_ip}")
            };
            if let Ok(mut pt) = state.obs_peer_text.lock() {
                *pt = last_peer_label.clone();
            }
        }

        let streaming = state.streaming.load(Ordering::Relaxed);
        let in_standby = streaming && cached_auto_standby && !obs_connected;

        if !streaming || in_standby {
            if !workers.is_empty() {
                for w in workers.drain(..) {
                    w.stop_now();
                }
                active_topo = BusTopology::Idle;
                SharedState::set_f32(&state.game_peak_bits, 0.0);
                SharedState::set_f32(&state.chat_peak_bits, 0.0);
                SharedState::set_f32(&state.music_peak_bits, 0.0);
            }
            let target_mode = if in_standby {
                "Eco Standby (0.00% CPU — Waiting for OBS)"
            } else {
                "Idle"
            };
            if let Ok(mut m) = state.capture_mode_text.lock() {
                if *m != target_mode {
                    *m = target_mode.to_string();
                }
            }
            thread::sleep(Duration::from_millis(120));
            next_tick = Instant::now();
            game_silent_ms = 0;
            chat_silent_ms = 0;
            music_silent_ms = 0;
            continue;
        }

        let dirty = state.config_dirty.swap(false, Ordering::Relaxed);
        let topo_interval = if state.is_ui_active() {
            Duration::from_millis(1500)
        } else {
            Duration::from_millis(3500)
        };
        if dirty || last_topo_check.elapsed() >= topo_interval {
            last_topo_check = Instant::now();
            let (new_topo, desc) = compute_bus_topology(&state);
            if let Ok(mut m) = state.capture_mode_text.lock() {
                if *m != desc {
                    *m = desc;
                }
            }

            let app_vols = state.config.lock().unwrap().app_volumes_pct.clone();
            if new_topo != active_topo {
                // Incremental WASAPI Worker Diff: keep untouched Game/Chat/Music streams alive with ZERO audio glitch!
                match &new_topo {
                    BusTopology::Idle => {
                        for w in workers.drain(..) {
                            w.stop_now();
                        }
                    }
                    BusTopology::ExcludeSingleGame(pid) => {
                        let already = workers.len() == 1
                            && workers[0].is_exclude
                            && workers[0].pid == *pid
                            && workers[0].bus == BUS_GAME;
                        if !already {
                            for w in workers.drain(..) {
                                w.stop_now();
                            }
                            workers.push(spawn_loopback_worker(
                                LoopbackKind::ExcludePid(*pid),
                                String::new(),
                                BUS_GAME,
                                1.0,
                                state.clone(),
                            ));
                        }
                    }
                    BusTopology::PerAppRouted(items) => {
                        let mut kept: Vec<CaptureWorker> = Vec::with_capacity(items.len());
                        for w in workers.drain(..) {
                            if !w.is_exclude
                                && items
                                    .iter()
                                    .any(|(pid, _, bus)| *pid == w.pid && *bus == w.bus)
                            {
                                kept.push(w);
                            } else {
                                w.stop_now();
                            }
                        }
                        for (pid, exe_key, bus) in items {
                            if !kept.iter().any(|w| w.pid == *pid && w.bus == *bus) {
                                let pct = app_vols.get(exe_key).copied().unwrap_or(100.0);
                                kept.push(spawn_loopback_worker(
                                    LoopbackKind::IncludePid(*pid),
                                    exe_key.clone(),
                                    *bus,
                                    fader_pct_to_gain(pct),
                                    state.clone(),
                                ));
                            }
                        }
                        workers = kept;
                    }
                }
                active_topo = new_topo;
            }
            for w in &workers {
                if !w.exe_key.is_empty() {
                    let pct = app_vols.get(&w.exe_key).copied().unwrap_or(100.0);
                    if let Ok(mut r) = w.ring.lock() {
                        r.gain = fader_pct_to_gain(pct);
                    }
                }
            }
        }

        let frame_samples = ((SAMPLE_RATE as usize) * (cached_frame_ms as usize)) / 1000;
        let frame_stereo = frame_samples * 2;
        let frame_dur = Duration::from_millis(cached_frame_ms as u64);
        next_tick += frame_dur;
        let now = Instant::now();
        if next_tick > now {
            timer.wait_until(next_tick);
        } else if now - next_tick > Duration::from_millis(35) {
            next_tick = now;
        }

        let mic_active = state.mic_gate_open.load(Ordering::Relaxed);
        let duck_mult = ducker.step_ms(&cached_duck, mic_active, cached_frame_ms as f32);
        SharedState::set_f32(&state.duck_gain_bits, duck_mult);

        let game_gain = if cached_game_muted {
            0.0
        } else {
            fader_pct_to_gain(cached_game_pct) * duck_mult
        };
        let chat_gain = if cached_chat_muted {
            0.0
        } else {
            let mult = if cached_duck.target == DuckTarget::GameAndChat {
                duck_mult
            } else {
                1.0
            };
            fader_pct_to_gain(cached_chat_pct) * mult
        };
        let music_gain = if cached_music_muted {
            0.0
        } else {
            fader_pct_to_gain(cached_music_pct) * duck_mult
        };

        let g_slice = &mut game_mix[..frame_stereo];
        g_slice.fill(0.0);
        let mut has_chat_worker = false;
        let mut has_music_worker = false;
        for w in &workers {
            if w.bus == BUS_CHAT {
                has_chat_worker = true;
            } else if w.bus == BUS_MUSIC {
                has_music_worker = true;
            }
        }
        let c_slice = &mut chat_mix[..frame_stereo];
        if has_chat_worker {
            c_slice.fill(0.0);
        }
        let m_slice = &mut music_mix[..frame_stereo];
        if has_music_worker {
            m_slice.fill(0.0);
        }
        for w in &workers {
            if let Ok(mut r) = w.ring.lock() {
                let avail = (r.samples.len() & !1).min(frame_stereo);
                if avail == 0 {
                    continue;
                }
                let g = r.gain;
                let dst: &mut [f32] = match w.bus {
                    BUS_CHAT => &mut c_slice[..],
                    BUS_MUSIC => &mut m_slice[..],
                    _ => &mut g_slice[..],
                };
                let (s1, s2) = r.samples.as_slices();
                let n1 = avail.min(s1.len());
                for i in 0..n1 {
                    dst[i] += s1[i] * g;
                }
                let rem = avail - n1;
                for i in 0..rem {
                    dst[n1 + i] += s2[i] * g;
                }
                r.samples.drain(..avail);
            }
        }

        // Transmit Game Bus (48200) — with 2s-hangover DTX silence skip!
        let mut g_peak = 0.0f32;
        for s in g_slice.iter_mut() {
            let v = (*s * game_gain).clamp(-1.0, 1.0);
            *s = v;
            if v.abs() > g_peak {
                g_peak = v.abs();
            }
        }
        SharedState::set_f32(&state.game_peak_bits, g_peak);

        if g_peak > 1e-4 {
            game_silent_ms = 0;
            game_dtx_keepalive_ms = 0;
        } else {
            game_silent_ms = game_silent_ms.saturating_add(cached_frame_ms);
        }

        if cached_dtx && game_silent_ms >= 2000 {
            game_dtx_keepalive_ms = game_dtx_keepalive_ms.saturating_add(cached_frame_ms);
            if game_dtx_keepalive_ms >= 500 {
                game_dtx_keepalive_ms = 0;
                let dtx = encode_dtx_keepalive(BUS_GAME, 2, game_seq);
                let _ = send_bus_packet_cached(&game_sock, &dtx, cached_game_addr, game_peer);
                g_prev.clear();
            }
        } else {
            encode_pcm_packet(BUS_GAME, 2, game_seq, g_slice, &mut g_pkt);
            if send_bus_packet_cached(&game_sock, &g_pkt, cached_game_addr, game_peer) {
                state.game_packets_sent.fetch_add(1, Ordering::Relaxed);
            }
            if cached_fec {
                if (game_seq & 1) == 0 {
                    g_prev.clear();
                    g_prev.extend_from_slice(&g_pkt[HEADER_SIZE..]);
                } else if !g_prev.is_empty() && g_prev.len() == g_pkt.len() - HEADER_SIZE {
                    encode_xor_parity(
                        BUS_GAME,
                        2,
                        game_seq,
                        &g_prev,
                        &g_pkt[HEADER_SIZE..],
                        &mut g_fec,
                    );
                    let _ = send_bus_packet_cached(&game_sock, &g_fec, cached_game_addr, game_peer);
                }
            }
            game_seq = game_seq.wrapping_add(1);
        }

        // Transmit Chat Bus (48201) ONLY if apps are routed to Chat OR OBS Chat source is connected!
        if has_chat_worker || chat_peer.is_some() {
            if !has_chat_worker {
                c_slice.fill(0.0);
            }
            let mut c_peak = 0.0f32;
            for s in c_slice.iter_mut() {
                let v = (*s * chat_gain).clamp(-1.0, 1.0);
                *s = v;
                if v.abs() > c_peak {
                    c_peak = v.abs();
                }
            }
            SharedState::set_f32(&state.chat_peak_bits, c_peak);

            if c_peak > 1e-4 {
                chat_silent_ms = 0;
                chat_dtx_keepalive_ms = 0;
            } else {
                chat_silent_ms = chat_silent_ms.saturating_add(cached_frame_ms);
            }

            if cached_dtx && chat_silent_ms >= 2000 {
                chat_dtx_keepalive_ms = chat_dtx_keepalive_ms.saturating_add(cached_frame_ms);
                if chat_dtx_keepalive_ms >= 500 {
                    chat_dtx_keepalive_ms = 0;
                    let dtx = encode_dtx_keepalive(BUS_CHAT, 2, chat_seq);
                    let _ = send_bus_packet_cached(&chat_sock, &dtx, cached_chat_addr, chat_peer);
                    c_prev.clear();
                }
            } else {
                encode_pcm_packet(BUS_CHAT, 2, chat_seq, c_slice, &mut c_pkt);
                if send_bus_packet_cached(&chat_sock, &c_pkt, cached_chat_addr, chat_peer) {
                    state.chat_packets_sent.fetch_add(1, Ordering::Relaxed);
                }
                if cached_fec {
                    if (chat_seq & 1) == 0 {
                        c_prev.clear();
                        c_prev.extend_from_slice(&c_pkt[HEADER_SIZE..]);
                    } else if !c_prev.is_empty() && c_prev.len() == c_pkt.len() - HEADER_SIZE {
                        encode_xor_parity(
                            BUS_CHAT,
                            2,
                            chat_seq,
                            &c_prev,
                            &c_pkt[HEADER_SIZE..],
                            &mut c_fec,
                        );
                        let _ =
                            send_bus_packet_cached(&chat_sock, &c_fec, cached_chat_addr, chat_peer);
                    }
                }
                chat_seq = chat_seq.wrapping_add(1);
            }
        } else {
            SharedState::set_f32(&state.chat_peak_bits, 0.0);
        }

        // Transmit Music / VOD Bus (48204) ONLY if apps are routed to Music OR OBS Music source is connected!
        if has_music_worker || music_peer.is_some() {
            if !has_music_worker {
                m_slice.fill(0.0);
            }
            let mut m_peak = 0.0f32;
            for s in m_slice.iter_mut() {
                let v = (*s * music_gain).clamp(-1.0, 1.0);
                *s = v;
                if v.abs() > m_peak {
                    m_peak = v.abs();
                }
            }
            SharedState::set_f32(&state.music_peak_bits, m_peak);

            if m_peak > 1e-4 {
                music_silent_ms = 0;
                music_dtx_keepalive_ms = 0;
            } else {
                music_silent_ms = music_silent_ms.saturating_add(cached_frame_ms);
            }

            if cached_dtx && music_silent_ms >= 2000 {
                music_dtx_keepalive_ms = music_dtx_keepalive_ms.saturating_add(cached_frame_ms);
                if music_dtx_keepalive_ms >= 500 {
                    music_dtx_keepalive_ms = 0;
                    let dtx = encode_dtx_keepalive(BUS_MUSIC, 2, music_seq);
                    let _ =
                        send_bus_packet_cached(&music_sock, &dtx, cached_music_addr, music_peer);
                    m_prev.clear();
                }
            } else {
                encode_pcm_packet(BUS_MUSIC, 2, music_seq, m_slice, &mut m_pkt);
                if send_bus_packet_cached(&music_sock, &m_pkt, cached_music_addr, music_peer) {
                    state.music_packets_sent.fetch_add(1, Ordering::Relaxed);
                }
                if cached_fec {
                    if (music_seq & 1) == 0 {
                        m_prev.clear();
                        m_prev.extend_from_slice(&m_pkt[HEADER_SIZE..]);
                    } else if !m_prev.is_empty() && m_prev.len() == m_pkt.len() - HEADER_SIZE {
                        encode_xor_parity(
                            BUS_MUSIC,
                            2,
                            music_seq,
                            &m_prev,
                            &m_pkt[HEADER_SIZE..],
                            &mut m_fec,
                        );
                        let _ = send_bus_packet_cached(
                            &music_sock,
                            &m_fec,
                            cached_music_addr,
                            music_peer,
                        );
                    }
                }
                music_seq = music_seq.wrapping_add(1);
            }
        } else {
            SharedState::set_f32(&state.music_peak_bits, 0.0);
        }
    }
}

/// Zero-idle Audio Return Receiver (UDP 48203): plays OBS Alerts / TTS / Browser Source audio
/// directly into Gaming PC headphones via on-demand WASAPI render.
/// - Sleeps in kernel `recv_from` when silent (`0.000%` CPU).
/// - Opens WASAPI render on first packet, closes cleanly after 2s silence.
/// - Self-PID exclusion guarantees OBS Alerts NEVER loop back into OBS Game/Chat/Music buses!
fn run_audio_return_loop(state: Arc<SharedState>) {
    let _com = ComGuard::new();
    let _mm = ProAudioGuard::enter();

    let mut bound_port = state.config.lock().unwrap().return_port;
    let bind_blocking = |port: u16| -> Option<UdpSocket> {
        let s = UdpSocket::bind(("0.0.0.0", port)).ok()?;
        let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
        Some(s)
    };
    let mut sock = bind_blocking(bound_port);
    let mut jitter = JitterFecReceiver::new(15);
    let mut player: Option<LocalMicMonitor> = None;
    let mut last_audio_at = Instant::now() - Duration::from_secs(10);
    let mut latest_seq: u32 = 0;

    let mut rx_buf = [0u8; 4096];
    let mut pcm_scratch = Vec::<u8>::with_capacity(4096);
    let mut stereo_f32 = Vec::<f32>::with_capacity(MAX_FRAME_SAMPLES * 2);

    let mut cached_ver = 0u64;
    let mut cached_enabled = true;
    let mut cached_muted = false;
    let mut cached_vol_pct = 85.0f32;
    let mut cached_port = bound_port;

    loop {
        let cur_ver = state.config_version.load(Ordering::Acquire);
        if cur_ver != cached_ver {
            cached_ver = cur_ver;
            let c = state.config.lock().unwrap();
            cached_enabled = c.return_enabled;
            cached_muted = c.return_muted;
            cached_vol_pct = c.return_volume_pct;
            cached_port = c.return_port;
        }
        if cached_port != bound_port || sock.is_none() {
            bound_port = cached_port;
            sock = bind_blocking(bound_port);
            if sock.is_none() {
                thread::sleep(Duration::from_millis(500));
                continue;
            }
        }

        // Release WASAPI render endpoint after 2s silence -> 0.000% idle CPU
        if player.is_some() && last_audio_at.elapsed() >= Duration::from_secs(2) {
            player = None;
            jitter.reset();
            state.return_active.store(false, Ordering::Relaxed);
            SharedState::set_f32(&state.return_peak_bits, 0.0);
        }

        let Some(ref s) = sock else {
            continue;
        };

        match s.recv_from(&mut rx_buf) {
            Ok((n, src)) if n >= HEADER_SIZE => {
                if let Some((_req_bus, _flags, ts_us)) = decode_hello_with_flags(&rx_buf[..n]) {
                    let pong = encode_pong(BUS_RETURN, ts_us);
                    let _ = s.send_to(&pong, src);
                    continue;
                }
                let Some(hdr) = PacketHeader::decode(&rx_buf[..n]) else {
                    continue;
                };
                if hdr.bus_id != BUS_RETURN {
                    continue;
                }
                if !cached_enabled {
                    continue;
                }

                let payload = &rx_buf[HEADER_SIZE..n];
                if hdr.flags == FLAG_PCM {
                    latest_seq = hdr.seq;
                    state.return_packets_recv.fetch_add(1, Ordering::Relaxed);
                    state.return_active.store(true, Ordering::Relaxed);
                    last_audio_at = Instant::now();
                }
                jitter.push_packet(hdr, payload);

                while let Some(ch) = jitter.pop_frame_into(latest_seq, &mut pcm_scratch) {
                    let gain = if cached_muted {
                        0.0
                    } else {
                        fader_pct_to_gain(cached_vol_pct)
                    };
                    stereo_f32.clear();
                    let mut peak = 0.0f32;
                    if ch == 1 {
                        for pair in pcm_scratch.chunks_exact(2) {
                            let v = (i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0
                                * gain)
                                .clamp(-1.0, 1.0);
                            if v.abs() > peak {
                                peak = v.abs();
                            }
                            stereo_f32.push(v);
                            stereo_f32.push(v);
                        }
                    } else {
                        for pair in pcm_scratch.chunks_exact(2) {
                            let v = (i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0
                                * gain)
                                .clamp(-1.0, 1.0);
                            if v.abs() > peak {
                                peak = v.abs();
                            }
                            stereo_f32.push(v);
                        }
                    }
                    SharedState::set_f32(&state.return_peak_bits, peak);

                    if gain > 0.0 && !stereo_f32.is_empty() {
                        if player.is_none() {
                            player = LocalMicMonitor::open();
                        }
                        if let Some(ref mon) = player {
                            let _ = mon.write_stereo(&stereo_f32);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// Optional lightweight WASAPI local monitor player for the 1-click "Mic Test" feature.
struct LocalMicMonitor {
    client: IAudioClient,
    render: IAudioRenderClient,
    buf_frames: u32,
}

impl LocalMicMonitor {
    fn open() -> Option<Self> {
        let client = activate_default_render().ok()?;
        let wfex = build_float_wfex(2);
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        unsafe {
            client
                .Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 400_000, 0, &wfex, None)
                .ok()?;
            let buf_frames = client.GetBufferSize().ok()?;
            let render = client.GetService::<IAudioRenderClient>().ok()?;
            client.Start().ok()?;
            Some(Self {
                client,
                render,
                buf_frames,
            })
        }
    }

    fn write_stereo(&self, stereo: &[f32]) -> usize {
        unsafe {
            let Ok(pad) = self.client.GetCurrentPadding() else {
                return 0;
            };
            let avail = self.buf_frames.saturating_sub(pad) as usize;
            let req_frames = stereo.len() / 2;
            let to_write = req_frames.min(avail);
            if to_write == 0 {
                return 0;
            }
            if let Ok(ptr) = self.render.GetBuffer(to_write as u32) {
                let dst = std::slice::from_raw_parts_mut(ptr as *mut f32, to_write * 2);
                dst.copy_from_slice(&stereo[..to_write * 2]);
                let _ = self.render.ReleaseBuffer(to_write as u32, 0);
                return to_write;
            }
            0
        }
    }

    fn write_mono_as_stereo(&self, mono: &[f32]) -> usize {
        unsafe {
            let Ok(pad) = self.client.GetCurrentPadding() else {
                return 0;
            };
            let avail = self.buf_frames.saturating_sub(pad) as usize;
            let to_write = mono.len().min(avail);
            if to_write == 0 {
                return 0;
            }
            if let Ok(ptr) = self.render.GetBuffer(to_write as u32) {
                let dst = std::slice::from_raw_parts_mut(ptr as *mut f32, to_write * 2);
                for (i, &s) in mono[..to_write].iter().enumerate() {
                    dst[i * 2] = s;
                    dst[i * 2 + 1] = s;
                }
                let _ = self.render.ReleaseBuffer(to_write as u32, 0);
                return to_write;
            }
            0
        }
    }
}

impl Drop for LocalMicMonitor {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

fn run_mic_loop(state: Arc<SharedState>) {
    let _com = ComGuard::new();
    let _mm = ProAudioGuard::enter();

    let mut bound_port = state.config.lock().unwrap().mic_port;
    let Some(mut sock) = bind_udp(bound_port) else {
        return;
    };
    let mut mic_peer: Option<(SocketAddr, Instant)> = None;
    let mut dsp = MicDspProcessor::new(SAMPLE_RATE);
    let mut monitor: Option<LocalMicMonitor> = None;

    let mut seq: u32 = 0;
    let mut fifo = VecDeque::<f32>::with_capacity(MAX_FRAME_SAMPLES * 4);
    let mut frame = vec![0.0f32; MAX_FRAME_SAMPLES];
    let mut pkt_buf = Vec::with_capacity(HEADER_SIZE + MAX_FRAME_SAMPLES * 2);
    let mut prev_payload = Vec::with_capacity(MAX_FRAME_SAMPLES * 2);
    let mut fec_buf = Vec::with_capacity(HEADER_SIZE + MAX_FRAME_SAMPLES * 2);
    let mut prev_ptt_down = false;

    loop {
        poll_obs_hello_and_reply_pong(&sock, BUS_MIC, &mut mic_peer, &state);

        let streaming = state.streaming.load(Ordering::Relaxed);
        let mic_test = state.mic_test_enabled.load(Ordering::Relaxed);
        let auto_standby = state.config.lock().unwrap().obs_auto_standby;
        let obs_needs_mic =
            !auto_standby || mic_peer.is_some() || state.obs_audio_active.load(Ordering::Relaxed);

        if (!streaming || !obs_needs_mic) && !mic_test {
            monitor = None;
            state.mic_gate_open.store(false, Ordering::Relaxed);
            SharedState::set_f32(&state.mic_peak_bits, 0.0);
            SharedState::set_f32(&state.mic_input_db_bits, -60.0);
            thread::sleep(Duration::from_millis(120));
            continue;
        }

        let (selected_dev, mic_port_cfg) = {
            let c = state.config.lock().unwrap();
            (c.mic_device_id.clone(), c.mic_port)
        };
        if mic_port_cfg != bound_port {
            if let Some(s) = bind_udp(mic_port_cfg) {
                sock = s;
                bound_port = mic_port_cfg;
            }
        }

        let client = match activate_mic_device(&selected_dev) {
            Ok(c) => c,
            Err(e) => {
                if let Ok(mut err) = state.last_error.lock() {
                    if err.is_empty() {
                        *err = format!("Mic activate: {e}");
                    }
                }
                thread::sleep(Duration::from_millis(500));
                continue;
            }
        };

        let wfex_mono = build_float_wfex(1);
        let mut cap_fmt = CapturedFormat {
            channels: 1,
            sample_rate: SAMPLE_RATE,
            is_float: true,
            bits_per_sample: 32,
        };

        unsafe {
            // Try event-driven WASAPI capture first (hardware wakes us only when audio arrives -> 3x fewer wakeups!)
            let f_auto_ev = AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            let f_auto =
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            let mut use_event = false;
            let mut init_err = String::new();
            let init_ok = match client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                f_auto_ev,
                200_000,
                0,
                &wfex_mono,
                None,
            ) {
                Ok(()) => {
                    use_event = true;
                    true
                }
                Err(_) => match client.Initialize(
                    AUDCLNT_SHAREMODE_SHARED,
                    f_auto,
                    200_000,
                    0,
                    &wfex_mono,
                    None,
                ) {
                    Ok(()) => true,
                    Err(e1) => match client.GetMixFormat() {
                        Ok(mix_ptr) => {
                            cap_fmt = inspect_wfex(mix_ptr);
                            let res = client.Initialize(
                                AUDCLNT_SHAREMODE_SHARED,
                                AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                                200_000,
                                0,
                                mix_ptr,
                                None,
                            );
                            let res = match res {
                                Ok(()) => {
                                    use_event = true;
                                    Ok(())
                                }
                                Err(_) => client.Initialize(
                                    AUDCLNT_SHAREMODE_SHARED,
                                    0,
                                    200_000,
                                    0,
                                    mix_ptr,
                                    None,
                                ),
                            };
                            CoTaskMemFree(Some(mix_ptr as *const _));
                            match res {
                                Ok(()) => true,
                                Err(e2) => {
                                    let s = format!("{e1}");
                                    if s.contains("0x80070005")
                                        || format!("{e2}").contains("0x80070005")
                                    {
                                        init_err = "Mic blocked by Windows Privacy (0x80070005): enable Settings > Privacy & security > Microphone > Let desktop apps access your microphone".to_string();
                                    } else {
                                        init_err = format!("Mic init failed: {e2}");
                                    }
                                    false
                                }
                            }
                        }
                        Err(e2) => {
                            init_err = format!("Mic init auto={e1} / GetMixFormat={e2}");
                            false
                        }
                    },
                },
            };

            if !init_ok {
                if let Ok(mut err) = state.last_error.lock() {
                    if err.is_empty() {
                        *err = init_err;
                    }
                }
                thread::sleep(Duration::from_millis(500));
                continue;
            }

            let mic_event = if use_event {
                match CreateEventW(None, false, false, None) {
                    Ok(ev) => {
                        if client.SetEventHandle(ev).is_err() {
                            let _ = CloseHandle(ev);
                            use_event = false;
                            HANDLE(std::ptr::null_mut())
                        } else {
                            ev
                        }
                    }
                    Err(_) => {
                        use_event = false;
                        HANDLE(std::ptr::null_mut())
                    }
                }
            } else {
                HANDLE(std::ptr::null_mut())
            };

            let Ok(cap) = client.GetService::<IAudioCaptureClient>() else {
                if use_event {
                    let _ = CloseHandle(mic_event);
                }
                thread::sleep(Duration::from_millis(500));
                continue;
            };
            if let Err(e) = client.Start() {
                if use_event {
                    let _ = CloseHandle(mic_event);
                }
                if let Ok(mut err) = state.last_error.lock() {
                    if err.is_empty() {
                        *err = format!("Mic Start: {e}");
                    }
                }
                thread::sleep(Duration::from_millis(500));
                continue;
            }
            if let Ok(mut err) = state.last_error.lock() {
                if err.starts_with("Mic ") {
                    err.clear();
                }
            }

            fifo.clear();
            let mut conv_stereo = Vec::<f32>::with_capacity(MAX_FRAME_SAMPLES * 2);
            let mut conv_scratch = Vec::<f32>::with_capacity(MAX_FRAME_SAMPLES * 2);

            // Lock-free config_version cache for mic hot path (0 mutex locks/sec steady state!)
            let mut cached_ver = 0u64;
            let mut cached_dev = selected_dev.clone();
            let mut cached_mic_port = bound_port;
            let mut cached_mic_addr: Option<SocketAddr> = None;
            let mut cached_mic_muted = false;
            let mut cached_mic_pct = 100.0f32;
            let mut cached_fec = false;
            let mut cached_frame_ms = 10u32;
            let mut cached_auto_standby = true;
            let mut cached_dtx = true;
            let mut cached_dsp = pulselink_dsp::MicDspConfig::default();
            let mut mic_silent_ms: u32 = 0;
            let mut mic_dtx_keepalive_ms: u32 = 0;

            let mut last_mic_hello = Instant::now() - Duration::from_secs(1);

            while state.streaming.load(Ordering::Relaxed)
                || state.mic_test_enabled.load(Ordering::Relaxed)
            {
                if last_mic_hello.elapsed() >= Duration::from_millis(200) {
                    last_mic_hello = Instant::now();
                    poll_obs_hello_and_reply_pong(&sock, BUS_MIC, &mut mic_peer, &state);
                }

                let want_mon = state.mic_test_enabled.load(Ordering::Relaxed);
                if want_mon && monitor.is_none() {
                    monitor = LocalMicMonitor::open();
                } else if !want_mon && monitor.is_some() {
                    monitor = None;
                }

                let cur_ver = state.config_version.load(Ordering::Acquire);
                if cur_ver != cached_ver {
                    cached_ver = cur_ver;
                    let eff_ip = state.effective_target_ip();
                    let link = state.companion.lock().unwrap().detected_link_type.clone();
                    let obs_wifi = state.obs_peer_is_wifi.load(Ordering::Relaxed);
                    {
                        let c = state.config.lock().unwrap();
                        cached_dev = c.mic_device_id.clone();
                        cached_mic_port = c.mic_port;
                        cached_mic_muted = c.mic_muted;
                        cached_mic_pct = c.mic_volume_pct;
                        cached_fec = c.effective_fec(&link, obs_wifi);
                        cached_frame_ms = c.normalized_frame_ms();
                        cached_auto_standby = c.obs_auto_standby;
                        cached_dtx = c.dtx_silence_skip;
                        cached_dsp = c.mic_dsp.clone();
                    }
                    cached_mic_addr = parse_target_addr(&eff_ip, cached_mic_port);
                }
                if cached_dev != selected_dev || cached_mic_port != bound_port {
                    break;
                }
                if !want_mon
                    && cached_auto_standby
                    && mic_peer.is_none()
                    && !state.obs_audio_active.load(Ordering::Relaxed)
                {
                    break;
                }

                if use_event {
                    let _ = WaitForSingleObject(mic_event, 15);
                } else {
                    thread::sleep(Duration::from_millis(5));
                }

                loop {
                    let pkt_len = match cap.GetNextPacketSize() {
                        Ok(n) if n > 0 => n,
                        _ => break,
                    };
                    let mut ptr: *mut u8 = std::ptr::null_mut();
                    let mut num_frames = 0u32;
                    let mut buf_flags = 0u32;
                    if cap
                        .GetBuffer(&mut ptr, &mut num_frames, &mut buf_flags, None, None)
                        .is_err()
                    {
                        break;
                    }
                    let count = num_frames as usize;
                    if (buf_flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || ptr.is_null() {
                        let out_n =
                            if cap_fmt.sample_rate == SAMPLE_RATE || cap_fmt.sample_rate == 0 {
                                count
                            } else {
                                ((count as f64) * (SAMPLE_RATE as f64 / cap_fmt.sample_rate as f64))
                                    .round()
                                    .max(1.0) as usize
                            };
                        for _ in 0..out_n {
                            fifo.push_back(0.0);
                        }
                    } else if cap_fmt.channels == 1
                        && cap_fmt.sample_rate == SAMPLE_RATE
                        && cap_fmt.is_float
                        && cap_fmt.bits_per_sample == 32
                    {
                        let slice = std::slice::from_raw_parts(ptr as *const f32, count);
                        fifo.extend(slice.iter().copied());
                    } else {
                        convert_to_48k_stereo(
                            ptr,
                            count,
                            &cap_fmt,
                            &mut conv_scratch,
                            &mut conv_stereo,
                        );
                        for pair in conv_stereo.chunks_exact(2) {
                            fifo.push_back(0.5 * (pair[0] + pair[1]));
                        }
                    }
                    let _ = cap.ReleaseBuffer(num_frames);
                    if pkt_len == 0 {
                        break;
                    }
                }

                let bus_gain = fader_pct_to_gain(cached_mic_pct);
                let ptt_down = is_vk_down(cached_dsp.ptt_vk);
                let ptm_down = is_vk_down(cached_dsp.ptm_vk);
                if cached_dsp.input_mode == MicInputMode::PushToTalk && !cached_mic_muted {
                    if ptt_down && !prev_ptt_down {
                        state.trigger_cue(CueKind::PttDown);
                    } else if !ptt_down && prev_ptt_down {
                        state.trigger_cue(CueKind::PttUp);
                    }
                }
                prev_ptt_down = ptt_down;
                let is_streaming_now = state.streaming.load(Ordering::Relaxed);

                let frame_samples = ((SAMPLE_RATE as usize) * (cached_frame_ms as usize)) / 1000;
                while fifo.len() >= frame_samples {
                    let f_slice = &mut frame[..frame_samples];
                    for slot in f_slice.iter_mut() {
                        *slot = fifo.pop_front().unwrap_or(0.0);
                    }
                    let telem = dsp.process_frame(
                        f_slice,
                        &cached_dsp,
                        bus_gain,
                        cached_mic_muted,
                        ptt_down,
                        ptm_down,
                    );
                    SharedState::set_f32(&state.mic_input_db_bits, telem.input_db);
                    SharedState::set_f32(&state.mic_peak_bits, telem.output_peak);
                    SharedState::set_f32(&state.mic_comp_gr_bits, telem.comp_gr_db);
                    state
                        .mic_gate_open
                        .store(telem.gate_open, Ordering::Relaxed);

                    if let Some(ref mon) = monitor {
                        mon.write_mono_as_stereo(f_slice);
                    }

                    if is_streaming_now {
                        if telem.output_peak > 1e-4 {
                            mic_silent_ms = 0;
                            mic_dtx_keepalive_ms = 0;
                        } else {
                            mic_silent_ms = mic_silent_ms.saturating_add(cached_frame_ms);
                        }

                        if cached_dtx && mic_silent_ms >= 2000 {
                            mic_dtx_keepalive_ms =
                                mic_dtx_keepalive_ms.saturating_add(cached_frame_ms);
                            if mic_dtx_keepalive_ms >= 500 {
                                mic_dtx_keepalive_ms = 0;
                                let dtx = encode_dtx_keepalive(BUS_MIC, 1, seq);
                                let _ =
                                    send_bus_packet_cached(&sock, &dtx, cached_mic_addr, mic_peer);
                                prev_payload.clear();
                            }
                        } else {
                            encode_pcm_packet(BUS_MIC, 1, seq, f_slice, &mut pkt_buf);
                            if send_bus_packet_cached(&sock, &pkt_buf, cached_mic_addr, mic_peer) {
                                state.mic_packets_sent.fetch_add(1, Ordering::Relaxed);
                            }
                            if cached_fec {
                                if (seq & 1) == 0 {
                                    prev_payload.clear();
                                    prev_payload.extend_from_slice(&pkt_buf[HEADER_SIZE..]);
                                } else if !prev_payload.is_empty()
                                    && prev_payload.len() == pkt_buf.len() - HEADER_SIZE
                                {
                                    encode_xor_parity(
                                        BUS_MIC,
                                        1,
                                        seq,
                                        &prev_payload,
                                        &pkt_buf[HEADER_SIZE..],
                                        &mut fec_buf,
                                    );
                                    let _ = send_bus_packet_cached(
                                        &sock,
                                        &fec_buf,
                                        cached_mic_addr,
                                        mic_peer,
                                    );
                                }
                            }
                            seq = seq.wrapping_add(1);
                        }
                    }
                }
            }

            let _ = client.Stop();
            if use_event {
                let _ = CloseHandle(mic_event);
            }
        }
    }
}
