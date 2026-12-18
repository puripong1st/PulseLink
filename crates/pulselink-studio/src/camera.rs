//! Zero-CPU Gaming PC Webcam -> OBS LAN Bridge (Windows Media Foundation).
//!
//! - Captures webcam's native hardware-compressed MJPEG frames directly (0% GPU, <0.5% CPU on Gaming PC).
//! - Falls back seamlessly to pure-Rust JPEG encoding if a camera only exposes YUY2 / NV12 / RGB24.
//! - On-demand hardware activation: webcam & LED turn OFF automatically the instant OBS and UI Preview disconnect
//!   or when Privacy Mute is toggled ON!
//! - Live hardware property control via IAMVideoProcAmp (Brightness) & IAMCameraControl (Exposure, Focus).

use crate::config::{CameraConfig, CameraDeviceInfo, CameraPropRange, SharedState};
use jpeg_encoder::{ColorType, Encoder};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use windows::core::{w, GUID, Interface, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Media::DirectShow::{
    CameraControl_Exposure, CameraControl_Flags_Auto, CameraControl_Flags_Manual,
    CameraControl_Focus, IAMCameraControl, IAMVideoProcAmp, VideoProcAmp_Brightness,
    VideoProcAmp_Flags_Manual,
};
use windows::Win32::Media::MediaFoundation::{
    IMFActivate, IMFMediaSource, IMFMediaType, IMFSourceReader, MFCreateAttributes,
    MFCreateSourceReaderFromMediaSource, MFEnumDeviceSources, MFShutdown, MFStartup,
    MFVideoFormat_MJPG, MFVideoFormat_NV12, MFVideoFormat_RGB24, MFVideoFormat_YUY2,
    MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
    MF_MT_SUBTYPE, MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR,
    MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_VERSION, MFSTARTUP_LITE,
};
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;

#[derive(Clone)]
pub struct PublishedCamFrame {
    pub seq: u64,
    pub width: u16,
    pub height: u16,
    pub fps: u16,
    pub mirror: bool,
    pub privacy_muted: bool,
    pub lip_sync_ms: i16,
    pub jpeg: Arc<Vec<u8>>,
}

pub struct CameraHub {
    obs_viewers: AtomicUsize,
    preview_viewers: AtomicUsize,
    seq: AtomicU64,
    latest: Mutex<Option<PublishedCamFrame>>,
    frame_cv: Condvar,
    wake_mu: Mutex<()>,
    wake_cv: Condvar,
}

impl CameraHub {
    fn new() -> Self {
        Self {
            obs_viewers: AtomicUsize::new(0),
            preview_viewers: AtomicUsize::new(0),
            seq: AtomicU64::new(0),
            latest: Mutex::new(None),
            frame_cv: Condvar::new(),
            wake_mu: Mutex::new(()),
            wake_cv: Condvar::new(),
        }
    }

    pub fn total_viewers(&self) -> usize {
        self.obs_viewers.load(Ordering::Relaxed) + self.preview_viewers.load(Ordering::Relaxed)
    }

    pub fn obs_viewers(&self) -> usize {
        self.obs_viewers.load(Ordering::Relaxed)
    }

    /// Lock-free latest published camera frame sequence number (for Wi-Fi latest-frame drop).
    #[inline]
    pub fn latest_seq(&self) -> u64 {
        self.seq.load(Ordering::Relaxed)
    }

    pub fn wake(&self) {
        let _g = self.wake_mu.lock().unwrap();
        self.wake_cv.notify_all();
    }

    pub fn publish(&self, mut frame: PublishedCamFrame) {
        let s = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        frame.seq = s;
        if let Ok(mut slot) = self.latest.lock() {
            *slot = Some(frame);
            self.frame_cv.notify_all();
        }
    }

    pub fn wait_next_frame(&self, last_seq: u64, timeout: Duration) -> Option<PublishedCamFrame> {
        let guard = self.latest.lock().unwrap();
        if let Some(ref f) = *guard {
            if f.seq > last_seq {
                return Some(f.clone());
            }
        }
        let (guard2, _) = self.frame_cv.wait_timeout(guard, timeout).unwrap();
        guard2
            .as_ref()
            .filter(|f| f.seq > last_seq)
            .cloned()
    }
}

static CAM_HUB: OnceLock<Arc<CameraHub>> = OnceLock::new();

pub fn hub() -> Arc<CameraHub> {
    CAM_HUB.get_or_init(|| Arc::new(CameraHub::new())).clone()
}

pub struct CamViewerGuard {
    is_obs: bool,
    hub: Arc<CameraHub>,
}

impl CamViewerGuard {
    pub fn acquire(is_obs: bool) -> Self {
        let h = hub();
        if is_obs {
            h.obs_viewers.fetch_add(1, Ordering::Relaxed);
        } else {
            h.preview_viewers.fetch_add(1, Ordering::Relaxed);
        }
        h.wake();
        Self { is_obs, hub: h }
    }
}

impl Drop for CamViewerGuard {
    fn drop(&mut self) {
        if self.is_obs {
            self.hub.obs_viewers.fetch_sub(1, Ordering::Relaxed);
        } else {
            self.hub.preview_viewers.fetch_sub(1, Ordering::Relaxed);
        }
        self.hub.wake();
    }
}

pub fn notify_camera_config_changed() {
    hub().wake();
}

pub fn open_windows_camera_settings() {
    thread::spawn(|| unsafe {
        ShellExecuteW(
            HWND(std::ptr::null_mut()),
            w!("open"),
            w!("ms-settings:camera"),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOW,
        );
    });
}

struct ComMfGuard;
impl ComMfGuard {
    fn enter() -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let _ = MFStartup(MF_VERSION, MFSTARTUP_LITE);
        }
        Self
    }
}
impl Drop for ComMfGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

unsafe fn get_activate_string(act: &IMFActivate, key: &GUID) -> String {
    let mut ptr = windows::core::PWSTR::null();
    let mut len = 0u32;
    if act.GetAllocatedString(key, &mut ptr, &mut len).is_ok() && !ptr.is_null() {
        let s = ptr.to_string().unwrap_or_default();
        CoTaskMemFree(Some(ptr.0 as *const _));
        s
    } else {
        String::new()
    }
}

pub fn enumerate_cameras() -> Vec<CameraDeviceInfo> {
    let mut out = Vec::new();
    unsafe {
        let mut attrs = None;
        if MFCreateAttributes(&mut attrs, 1).is_err() {
            return out;
        }
        let Some(attrs) = attrs else { return out };
        if attrs
            .SetGUID(
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
            )
            .is_err()
        {
            return out;
        }

        let mut devices_ptr: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count = 0u32;
        if MFEnumDeviceSources(&attrs, &mut devices_ptr, &mut count).is_err()
            || devices_ptr.is_null()
        {
            return out;
        }

        let slice = std::slice::from_raw_parts_mut(devices_ptr, count as usize);
        for slot in slice.iter_mut() {
            if let Some(act) = slot.take() {
                let name = get_activate_string(&act, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME);
                let sym = get_activate_string(
                    &act,
                    &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
                );
                if !sym.is_empty() {
                    out.push(CameraDeviceInfo {
                        sym_link: sym,
                        name: if name.is_empty() {
                            "USB Camera".to_string()
                        } else {
                            name
                        },
                    });
                }
            }
        }
        CoTaskMemFree(Some(devices_ptr as *const _));
    }
    out
}

unsafe fn open_media_source(sym_link: &str) -> Result<IMFMediaSource, String> {
    let mut attrs = None;
    MFCreateAttributes(&mut attrs, 1).map_err(|e| format!("MFCreateAttributes: {e}"))?;
    let attrs = attrs.ok_or_else(|| "MFCreateAttributes null".to_string())?;
    attrs
        .SetGUID(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        )
        .map_err(|e| format!("SetGUID: {e}"))?;

    let mut devices_ptr: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0u32;
    MFEnumDeviceSources(&attrs, &mut devices_ptr, &mut count)
        .map_err(|e| format!("MFEnumDeviceSources: {e}"))?;
    if devices_ptr.is_null() || count == 0 {
        return Err("No webcam detected on Gaming PC".to_string());
    }

    let slice = std::slice::from_raw_parts_mut(devices_ptr, count as usize);
    let mut chosen: Option<IMFActivate> = None;
    let mut first: Option<IMFActivate> = None;

    for slot in slice.iter_mut() {
        if let Some(act) = slot.take() {
            let sym = get_activate_string(
                &act,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
            );
            if !sym_link.is_empty() && sym.eq_ignore_ascii_case(sym_link) {
                chosen = Some(act);
            } else if first.is_none() {
                first = Some(act);
            }
        }
    }
    CoTaskMemFree(Some(devices_ptr as *const _));

    let act = chosen
        .or(first)
        .ok_or_else(|| "Selected webcam not found".to_string())?;
    act.ActivateObject::<IMFMediaSource>()
        .map_err(|e| format!("Activate webcam failed (may be in use by another app): {e}"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RawPixFmt {
    Mjpg,
    Yuy2,
    Nv12,
    Rgb24,
}

unsafe fn pick_and_configure_media_type(
    reader: &IMFSourceReader,
    req_w: u32,
    req_h: u32,
    req_fps: u32,
) -> Result<(u16, u16, u16, RawPixFmt), String> {
    let mut best: Option<(i64, IMFMediaType, u32, u32, u32, RawPixFmt)> = None;

    for idx in 0u32..256 {
        let Ok(mt) = reader.GetNativeMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, idx)
        else {
            break;
        };
        let Ok(sub) = mt.GetGUID(&MF_MT_SUBTYPE) else {
            continue;
        };
        let fmt = if sub == MFVideoFormat_MJPG {
            RawPixFmt::Mjpg
        } else if sub == MFVideoFormat_YUY2 {
            RawPixFmt::Yuy2
        } else if sub == MFVideoFormat_NV12 {
            RawPixFmt::Nv12
        } else if sub == MFVideoFormat_RGB24 {
            RawPixFmt::Rgb24
        } else {
            continue;
        };

        let Ok(size_u64) = mt.GetUINT64(&MF_MT_FRAME_SIZE) else {
            continue;
        };
        let w = (size_u64 >> 32) as u32;
        let h = (size_u64 & 0xFFFF_FFFF) as u32;
        if w == 0 || h == 0 || w > 3840 || h > 2160 {
            continue;
        }
        let fps = mt
            .GetUINT64(&MF_MT_FRAME_RATE)
            .ok()
            .map(|r| {
                let num = (r >> 32) as u32;
                let den = (r & 0xFFFF_FFFF) as u32;
                if den > 0 {
                    (num + den / 2) / den
                } else {
                    30
                }
            })
            .unwrap_or(30)
            .clamp(5, 120);

        // Score lower = better. Strongly prefer native MJPEG (0% CPU encode) + exact resolution/FPS.
        let fmt_penalty: i64 = match fmt {
            RawPixFmt::Mjpg => 0,
            RawPixFmt::Yuy2 => 50_000,
            RawPixFmt::Nv12 => 60_000,
            RawPixFmt::Rgb24 => 70_000,
        };
        let res_diff = (w as i64 - req_w as i64).abs() * 12 + (h as i64 - req_h as i64).abs() * 12;
        let fps_diff = (fps as i64 - req_fps as i64).abs() * 180;
        let score = fmt_penalty + res_diff + fps_diff;

        let take = match &best {
            None => true,
            Some((best_score, _, _, _, _, _)) => score < *best_score,
        };
        if take {
            best = Some((score, mt, w, h, fps, fmt));
        }
    }

    let (_, mt, w, h, fps, fmt) =
        best.ok_or_else(|| "Webcam exposes no compatible MJPEG/YUY2/NV12 stream".to_string())?;
    reader
        .SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, None, &mt)
        .map_err(|e| format!("SetCurrentMediaType failed: {e}"))?;
    Ok((w as u16, h as u16, fps as u16, fmt))
}

unsafe fn query_camera_props(
    source: &IMFMediaSource,
) -> (CameraPropRange, CameraPropRange, CameraPropRange) {
    let mut b_range = CameraPropRange::default();
    let mut e_range = CameraPropRange::default();
    let mut f_range = CameraPropRange::default();

    if let Ok(amp) = source.cast::<IAMVideoProcAmp>() {
        let (mut min, mut max, mut step, mut def, mut caps) = (0, 0, 1, 0, 0);
        if amp
            .GetRange(
                VideoProcAmp_Brightness.0,
                &mut min,
                &mut max,
                &mut step,
                &mut def,
                &mut caps,
            )
            .is_ok()
        {
            let (mut cur, mut flg) = (def, 0);
            let _ = amp.Get(VideoProcAmp_Brightness.0, &mut cur, &mut flg);
            b_range = CameraPropRange {
                supported: true,
                min,
                max,
                step: step.max(1),
                default: def,
                current: cur,
                auto: false,
            };
        }
    }

    if let Ok(ctrl) = source.cast::<IAMCameraControl>() {
        let (mut min, mut max, mut step, mut def, mut caps) = (0, 0, 1, 0, 0);
        if ctrl
            .GetRange(
                CameraControl_Exposure.0,
                &mut min,
                &mut max,
                &mut step,
                &mut def,
                &mut caps,
            )
            .is_ok()
        {
            let (mut cur, mut flg) = (def, 0);
            let _ = ctrl.Get(CameraControl_Exposure.0, &mut cur, &mut flg);
            e_range = CameraPropRange {
                supported: true,
                min,
                max,
                step: step.max(1),
                default: def,
                current: cur,
                auto: (flg & CameraControl_Flags_Auto.0) != 0,
            };
        }
        if ctrl
            .GetRange(
                CameraControl_Focus.0,
                &mut min,
                &mut max,
                &mut step,
                &mut def,
                &mut caps,
            )
            .is_ok()
        {
            let (mut cur, mut flg) = (def, 0);
            let _ = ctrl.Get(CameraControl_Focus.0, &mut cur, &mut flg);
            f_range = CameraPropRange {
                supported: true,
                min,
                max,
                step: step.max(1),
                default: def,
                current: cur,
                auto: (flg & CameraControl_Flags_Auto.0) != 0,
            };
        }
    }

    (b_range, e_range, f_range)
}

unsafe fn apply_camera_props(
    source: &IMFMediaSource,
    cfg: &CameraConfig,
    br: &CameraPropRange,
    er: &CameraPropRange,
    fr: &CameraPropRange,
) {
    if br.supported {
        if let Some(b) = cfg.brightness {
            if let Ok(amp) = source.cast::<IAMVideoProcAmp>() {
                let clamped = b.clamp(br.min, br.max);
                let _ = amp.Set(VideoProcAmp_Brightness.0, clamped, VideoProcAmp_Flags_Manual.0);
            }
        }
    }
    if let Ok(ctrl) = source.cast::<IAMCameraControl>() {
        if er.supported {
            let exp_flag = if cfg.exposure_auto {
                CameraControl_Flags_Auto.0
            } else {
                CameraControl_Flags_Manual.0
            };
            let val = if cfg.exposure_auto {
                er.default
            } else {
                cfg.exposure.clamp(er.min, er.max)
            };
            let _ = ctrl.Set(CameraControl_Exposure.0, val, exp_flag);
        }
        if fr.supported {
            let foc_flag = if cfg.focus_auto {
                CameraControl_Flags_Auto.0
            } else {
                CameraControl_Flags_Manual.0
            };
            let val = if cfg.focus_auto {
                fr.default
            } else {
                cfg.focus.clamp(fr.min, fr.max)
            };
            let _ = ctrl.Set(CameraControl_Focus.0, val, foc_flag);
        }
    }
}

#[inline]
fn clamp_u8(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

#[inline]
fn yuv_to_rgb(y: i32, u: i32, v: i32) -> [u8; 3] {
    let c = y - 16;
    let d = u - 128;
    let e = v - 128;
    let r = (298 * c + 409 * e + 128) >> 8;
    let g = (298 * c - 100 * d - 208 * e + 128) >> 8;
    let b = (298 * c + 516 * d + 128) >> 8;
    [clamp_u8(r), clamp_u8(g), clamp_u8(b)]
}

/// Fallback pure-Rust encoder ONLY used if a webcam doesn't support hardware MJPEG.
fn encode_fallback_jpeg(
    raw: &[u8],
    w: usize,
    h: usize,
    fmt: RawPixFmt,
    rgb_scratch: &mut Vec<u8>,
) -> Option<Vec<u8>> {
    rgb_scratch.clear();
    rgb_scratch.resize(w * h * 3, 0);
    match fmt {
        RawPixFmt::Mjpg => return Some(raw.to_vec()),
        RawPixFmt::Rgb24 => {
            if raw.len() < w * h * 3 {
                return None;
            }
            // Windows MF RGB24 is typically BGR bottom-up; swap B/R
            for i in 0..(w * h) {
                rgb_scratch[i * 3] = raw[i * 3 + 2];
                rgb_scratch[i * 3 + 1] = raw[i * 3 + 1];
                rgb_scratch[i * 3 + 2] = raw[i * 3];
            }
        }
        RawPixFmt::Yuy2 => {
            if raw.len() < w * h * 2 {
                return None;
            }
            let pairs = (w * h) / 2;
            for p in 0..pairs {
                let y0 = raw[p * 4] as i32;
                let u = raw[p * 4 + 1] as i32;
                let y1 = raw[p * 4 + 2] as i32;
                let v = raw[p * 4 + 3] as i32;
                let c0 = yuv_to_rgb(y0, u, v);
                let c1 = yuv_to_rgb(y1, u, v);
                let o = p * 6;
                rgb_scratch[o..o + 3].copy_from_slice(&c0);
                rgb_scratch[o + 3..o + 6].copy_from_slice(&c1);
            }
        }
        RawPixFmt::Nv12 => {
            let y_size = w * h;
            if raw.len() < y_size + y_size / 2 {
                return None;
            }
            let uv_plane = &raw[y_size..];
            for row in 0..h {
                let uv_row = (row / 2) * w;
                for col in 0..w {
                    let y = raw[row * w + col] as i32;
                    let uv_idx = uv_row + (col & !1);
                    let u = uv_plane[uv_idx] as i32;
                    let v = uv_plane[uv_idx + 1] as i32;
                    let c = yuv_to_rgb(y, u, v);
                    let o = (row * w + col) * 3;
                    rgb_scratch[o..o + 3].copy_from_slice(&c);
                }
            }
        }
    }

    let mut out = Vec::with_capacity(65_536);
    let enc = Encoder::new(&mut out, 82);
    enc.encode(rgb_scratch, w as u16, h as u16, ColorType::Rgb)
        .ok()?;
    Some(out)
}

pub fn start_camera_engine(state: Arc<SharedState>) {
    // 1. UI-activity-gated camera device scanner (0% PnP/MF wakeups during Sleep-to-Tray!)
    {
        let st = state.clone();
        thread::spawn(move || {
            let _guard = ComMfGuard::enter();
            let mut initial = true;
            loop {
                if initial || st.is_ui_active() {
                    initial = false;
                    let cams = enumerate_cameras();
                    if let Ok(mut g) = st.cameras.lock() {
                        *g = cams;
                    }
                    thread::sleep(Duration::from_secs(5));
                } else {
                    thread::sleep(Duration::from_secs(3));
                }
            }
        });
    }

    // 2. On-demand webcam capture worker (webcam LED stays OFF whenever unused or Privacy Muted!)
    {
        let st = state.clone();
        thread::spawn(move || run_camera_capture_loop(st));
    }
}

fn run_camera_capture_loop(state: Arc<SharedState>) {
    let _guard = ComMfGuard::enter();
    let h = hub();
    let mut rgb_scratch = Vec::<u8>::new();

    loop {
        let viewers = h.total_viewers();
        let obs_v = h.obs_viewers();
        let cfg = state.config.lock().unwrap().camera.clone();

        if let Ok(mut cs) = state.camera_status.lock() {
            cs.viewers = viewers;
            cs.obs_viewers = obs_v;
        }

        // If no viewers OR disabled OR privacy muted -> keep webcam hardware closed (LED OFF!)
        if viewers == 0 || !cfg.enabled || cfg.privacy_muted {
            if let Ok(mut cs) = state.camera_status.lock() {
                cs.active = false;
                cs.actual_fps = 0.0;
                if viewers == 0 || !cfg.enabled || cfg.privacy_muted {
                    cs.last_error.clear();
                }
            }
            // If OBS is connected while privacy-muted or disabled, push an empty privacy header so OBS clears frame
            if viewers > 0 && (cfg.privacy_muted || !cfg.enabled) {
                h.publish(PublishedCamFrame {
                    seq: 0,
                    width: cfg.width.min(3840) as u16,
                    height: cfg.height.min(2160) as u16,
                    fps: cfg.fps.min(120) as u16,
                    mirror: cfg.mirror,
                    privacy_muted: true,
                    lip_sync_ms: cfg.lip_sync_ms.clamp(-500, 500) as i16,
                    jpeg: Arc::new(Vec::new()),
                });
            }
            let g = h.wake_mu.lock().unwrap();
            let _ = h.wake_cv.wait_timeout(g, Duration::from_millis(300));
            continue;
        }

        // Open Media Foundation webcam source + reader
        let opened = unsafe {
            open_media_source(&cfg.device_sym_link).and_then(|source| {
                let (br, er, fr) = query_camera_props(&source);
                apply_camera_props(&source, &cfg, &br, &er, &fr);
                let reader = MFCreateSourceReaderFromMediaSource(&source, None)
                    .map_err(|e| format!("MFCreateSourceReader: {e}"))?;
                let mode = pick_and_configure_media_type(&reader, cfg.width, cfg.height, cfg.fps)?;
                Ok((source, reader, mode, (br, er, fr)))
            })
        };

        let (source, reader, (act_w, act_h, act_fps, pix_fmt), (br, er, fr)) = match opened {
            Ok(v) => v,
            Err(e) => {
                if let Ok(mut cs) = state.camera_status.lock() {
                    cs.active = false;
                    cs.last_error = e;
                }
                thread::sleep(Duration::from_millis(900));
                continue;
            }
        };

        if let Ok(mut cs) = state.camera_status.lock() {
            cs.active = true;
            cs.actual_width = act_w;
            cs.actual_height = act_h;
            cs.native_mjpeg = pix_fmt == RawPixFmt::Mjpg;
            cs.last_error.clear();
            cs.brightness_range = br.clone();
            cs.exposure_range = er.clone();
            cs.focus_range = fr.clone();
        }

        let open_sym = cfg.device_sym_link.clone();
        let open_w = cfg.width;
        let open_h = cfg.height;
        let open_fps = cfg.fps;
        let mut fps_window_start = Instant::now();
        let mut fps_frames = 0u32;

        loop {
            let viewers_now = h.total_viewers();
            let obs_now = h.obs_viewers();
            let cur_cfg = state.config.lock().unwrap().camera.clone();
            if viewers_now == 0 || !cur_cfg.enabled || cur_cfg.privacy_muted {
                break;
            }
            if cur_cfg.device_sym_link != open_sym
                || cur_cfg.width != open_w
                || cur_cfg.height != open_h
                || cur_cfg.fps != open_fps
            {
                // Re-open camera with new device / resolution / FPS
                break;
            }
            if state.camera_dirty.swap(false, Ordering::Relaxed) {
                unsafe {
                    apply_camera_props(&source, &cur_cfg, &br, &er, &fr);
                }
            }

            let mut stream_idx = 0u32;
            let mut flags = 0u32;
            let mut timestamp = 0i64;
            let mut sample = None;
            let read_res = unsafe {
                reader.ReadSample(
                    MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                    0,
                    Some(&mut stream_idx),
                    Some(&mut flags),
                    Some(&mut timestamp),
                    Some(&mut sample),
                )
            };

            let fatal_flags =
                (MF_SOURCE_READERF_ERROR.0 | MF_SOURCE_READERF_ENDOFSTREAM.0) as u32;
            if read_res.is_err() || (flags & fatal_flags) != 0 {
                if let Ok(mut cs) = state.camera_status.lock() {
                    cs.last_error = "Webcam disconnected or stream interrupted".to_string();
                }
                break;
            }

            let Some(sample) = sample else {
                thread::sleep(Duration::from_millis(2));
                continue;
            };

            let jpeg_opt: Option<Vec<u8>> = unsafe {
                if let Ok(buf) = sample.ConvertToContiguousBuffer() {
                    let mut ptr = std::ptr::null_mut();
                    let mut cur_len = 0u32;
                    let mut max_len = 0u32;
                    if buf
                        .Lock(&mut ptr, Some(&mut max_len), Some(&mut cur_len))
                        .is_ok()
                        && !ptr.is_null()
                        && cur_len > 16
                    {
                        let raw = std::slice::from_raw_parts(ptr, cur_len as usize);
                        let res = if pix_fmt == RawPixFmt::Mjpg {
                            // Verify JPEG SOI (FF D8)
                            if raw.len() >= 4 && raw[0] == 0xFF && raw[1] == 0xD8 {
                                Some(raw.to_vec())
                            } else {
                                None
                            }
                        } else {
                            encode_fallback_jpeg(
                                raw,
                                act_w as usize,
                                act_h as usize,
                                pix_fmt,
                                &mut rgb_scratch,
                            )
                        };
                        let _ = buf.Unlock();
                        res
                    } else {
                        None
                    }
                } else {
                    None
                }
            };

            if let Some(jpeg) = jpeg_opt {
                fps_frames += 1;
                if fps_window_start.elapsed() >= Duration::from_secs(1) {
                    let elapsed = fps_window_start.elapsed().as_secs_f32().max(0.01);
                    let measured = fps_frames as f32 / elapsed;
                    fps_frames = 0;
                    fps_window_start = Instant::now();
                    if let Ok(mut cs) = state.camera_status.lock() {
                        cs.viewers = viewers_now;
                        cs.obs_viewers = obs_now;
                        cs.actual_fps = measured;
                    }
                }

                h.publish(PublishedCamFrame {
                    seq: 0,
                    width: act_w,
                    height: act_h,
                    fps: act_fps,
                    mirror: cur_cfg.mirror,
                    privacy_muted: false,
                    lip_sync_ms: cur_cfg.lip_sync_ms.clamp(-500, 500) as i16,
                    jpeg: Arc::new(jpeg),
                });
            }
        }

        // Explicitly shut down hardware source so the webcam LED turns OFF immediately!
        drop(reader);
        unsafe {
            let _ = source.Shutdown();
        }
        drop(source);

        if let Ok(mut cs) = state.camera_status.lock() {
            cs.active = false;
            cs.actual_fps = 0.0;
        }
    }
}
