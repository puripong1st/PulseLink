#![windows_subsystem = "windows"]

mod audio;
mod camera;
mod companion;
mod config;
mod icons;
mod server;
mod updater;

use config::{SharedState, StudioConfig, APP_VERSION};
use pulselink_dsp::CueKind;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetMessageW, LoadIconW, PostQuitMessage, RegisterClassW, SetForegroundWindow,
    TrackPopupMenu, TranslateMessage, MF_CHECKED, MF_SEPARATOR, MF_STRING, MSG, SW_SHOW,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_COMMAND, WM_DESTROY,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
};

const WM_TRAY: u32 = WM_APP + 1;
const ID_OPEN_UI: usize = 1001;
const ID_TOGGLE_STREAM: usize = 1002;
const ID_MUTE_GAME: usize = 1003;
const ID_MUTE_CHAT: usize = 1004;
const ID_MUTE_MIC: usize = 1005;
const ID_MUTE_CAM: usize = 1006;
const ID_MUTE_MUSIC: usize = 1007;
const ID_MUTE_RETURN: usize = 1008;
const ID_PROF_BASE: usize = 1100;
const ID_PROF_MAX: usize = 1199;
const ID_CHECK_UPD: usize = 1220;
const ID_QUIT: usize = 1299;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static STATE: OnceLock<Arc<SharedState>> = OnceLock::new();

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Launch PulseLink Studio in clean native app-mode (Edge WebView2/Chromium --app=) so
/// closing the window completely frees 100% of UI RAM & GPU while PulseLink stays in System Tray!
fn launch_studio_window(port: u16) {
    let url = format!("http://127.0.0.1:{port}");
    let profile_dir = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("PulseLink")
        .join("studio-ui");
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
                .arg("--window-size=1180,800")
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

    // Fallback: system default browser
    let wurl = to_wide(&url);
    unsafe {
        ShellExecuteW(
            HWND(std::ptr::null_mut()),
            w!("open"),
            PCWSTR(wurl.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOW,
        );
    }
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let Some(st) = STATE.get() else { return };
    let (lang, game_m, chat_m, music_m, mic_m, ret_m, cam_m, active_prof, profiles) = {
        let c = st.config.lock().unwrap();
        (
            c.lang.clone(),
            c.game_muted,
            c.chat_muted,
            c.music_muted,
            c.mic_muted,
            c.return_muted,
            c.camera.privacy_muted,
            c.active_profile.clone(),
            c.profiles
                .iter()
                .map(|p| (p.id.clone(), p.name_th.clone(), p.name_en.clone()))
                .collect::<Vec<_>>(),
        )
    };
    let streaming = st.streaming.load(Ordering::Relaxed);
    let th = lang == "th";

    let Ok(menu) = CreatePopupMenu() else { return };
    let add = |id: usize, txt: &str, checked: bool| {
        let wt = to_wide(txt);
        let flags = if checked {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let _ = AppendMenuW(menu, flags, id, PCWSTR(wt.as_ptr()));
    };

    add(
        ID_OPEN_UI,
        if th {
            "เปิดหน้าต่าง PulseLink Studio"
        } else {
            "Open PulseLink Studio"
        },
        false,
    );
    add(
        ID_TOGGLE_STREAM,
        if streaming {
            if th {
                "หยุดส่งเสียงเข้า OBS"
            } else {
                "Stop Audio Stream"
            }
        } else if th {
            "เริ่มส่งเสียงเข้า OBS"
        } else {
            "Start Audio Stream"
        },
        streaming,
    );
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    add(
        ID_MUTE_MIC,
        if th {
            "ปิดไมค์ (Mute Mic)"
        } else {
            "Mute Mic"
        },
        mic_m,
    );
    add(
        ID_MUTE_CAM,
        if th {
            "ปิดกล้องด่วน (Privacy Mute)"
        } else {
            "Camera Privacy Mute"
        },
        cam_m,
    );
    add(
        ID_MUTE_GAME,
        if th {
            "ปิดเสียง Game Bus"
        } else {
            "Mute Game Bus"
        },
        game_m,
    );
    add(
        ID_MUTE_CHAT,
        if th {
            "ปิดเสียง Chat Bus"
        } else {
            "Mute Chat Bus"
        },
        chat_m,
    );
    add(
        ID_MUTE_MUSIC,
        if th {
            "ปิดเสียง Music / VOD Bus"
        } else {
            "Mute Music / VOD Bus"
        },
        music_m,
    );
    add(
        ID_MUTE_RETURN,
        if th {
            "ปิดเสียงแจ้งเตือนจาก OBS (Return)"
        } else {
            "Mute OBS Alerts Return"
        },
        ret_m,
    );
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    for (idx, (id, name_th, name_en)) in profiles.iter().take(32).enumerate() {
        let label = if th {
            format!("โปรไฟล์: {name_th}")
        } else {
            format!("Profile: {name_en}")
        };
        add(ID_PROF_BASE + idx, &label, active_prof == *id);
    }
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    add(
        ID_CHECK_UPD,
        if th {
            "ตรวจสอบอัปเดต…"
        } else {
            "Check for Updates…"
        },
        false,
    );
    add(
        ID_QUIT,
        if th {
            "ออกจาก PulseLink"
        } else {
            "Quit PulseLink"
        },
        false,
    );

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN,
        pt.x,
        pt.y,
        0,
        hwnd,
        None,
    );
    let _ = DestroyMenu(menu);
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                if let Some(st) = STATE.get() {
                    let port = st.config.lock().unwrap().web_port;
                    launch_studio_window(port);
                }
            } else if ev == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            if let Some(st) = STATE.get() {
                match id {
                    ID_OPEN_UI => {
                        let port = st.config.lock().unwrap().web_port;
                        launch_studio_window(port);
                    }
                    ID_TOGGLE_STREAM => {
                        let next = !st.streaming.load(Ordering::Relaxed);
                        st.streaming.store(next, Ordering::Relaxed);
                        st.config_dirty.store(true, Ordering::Relaxed);
                    }
                    ID_MUTE_GAME => {
                        let mut c = st.config.lock().unwrap();
                        c.game_muted = !c.game_muted;
                        if let Err(error) = c.save() {
                            eprintln!("[PulseLink] Failed to save settings: {error}");
                        }
                        st.bump_config_version();
                    }
                    ID_MUTE_CHAT => {
                        let mut c = st.config.lock().unwrap();
                        c.chat_muted = !c.chat_muted;
                        if let Err(error) = c.save() {
                            eprintln!("[PulseLink] Failed to save settings: {error}");
                        }
                        st.bump_config_version();
                    }
                    ID_MUTE_MUSIC => {
                        let mut c = st.config.lock().unwrap();
                        c.music_muted = !c.music_muted;
                        if let Err(error) = c.save() {
                            eprintln!("[PulseLink] Failed to save settings: {error}");
                        }
                        st.bump_config_version();
                    }
                    ID_MUTE_RETURN => {
                        let mut c = st.config.lock().unwrap();
                        c.return_muted = !c.return_muted;
                        if let Err(error) = c.save() {
                            eprintln!("[PulseLink] Failed to save settings: {error}");
                        }
                        st.bump_config_version();
                    }
                    ID_MUTE_MIC => {
                        let muted = {
                            let mut c = st.config.lock().unwrap();
                            c.mic_muted = !c.mic_muted;
                            if let Err(error) = c.save() {
                                eprintln!("[PulseLink] Failed to save settings: {error}");
                            }
                            st.bump_config_version();
                            c.mic_muted
                        };
                        st.trigger_cue(if muted {
                            CueKind::MicMuted
                        } else {
                            CueKind::MicUnmuted
                        });
                    }
                    ID_MUTE_CAM => {
                        let muted = {
                            let mut c = st.config.lock().unwrap();
                            c.camera.privacy_muted = !c.camera.privacy_muted;
                            if let Err(error) = c.save() {
                                eprintln!("[PulseLink] Failed to save settings: {error}");
                            }
                            st.bump_config_version();
                            c.camera.privacy_muted
                        };
                        st.camera_dirty.store(true, Ordering::Relaxed);
                        camera::notify_camera_config_changed();
                        st.trigger_cue(if muted {
                            CueKind::CamMuted
                        } else {
                            CueKind::CamUnmuted
                        });
                    }
                    id if (ID_PROF_BASE..=ID_PROF_MAX).contains(&id) => {
                        let idx = id - ID_PROF_BASE;
                        let mut c = st.config.lock().unwrap();
                        if let Some(pid) = c.profiles.get(idx).map(|p| p.id.clone()) {
                            if let Err(error) = c.apply_profile(&pid) {
                                eprintln!("[PulseLink] Failed to apply profile: {error}");
                            }
                            st.sync_hot_atomics_from_cfg(&c);
                            st.config_dirty.store(true, Ordering::Relaxed);
                        }
                    }
                    ID_CHECK_UPD => {
                        updater::check_for_updates_async(st.clone());
                        let port = st.config.lock().unwrap().web_port;
                        launch_studio_window(port);
                    }
                    ID_QUIT => {
                        st.streaming.store(false, Ordering::Relaxed);
                        st.mic_test_enabled.store(false, Ordering::Relaxed);
                        PostQuitMessage(0);
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let silent_tray = args.iter().any(|a| a == "--minimized" || a == "--tray");

    let cfg = StudioConfig::load();
    let auto_start = cfg.auto_start;
    let web_port = cfg.web_port;

    let state = SharedState::new(cfg);
    if auto_start {
        state.streaming.store(true, Ordering::Relaxed);
    }
    let _ = STATE.set(state.clone());

    audio::start_audio_engine(state.clone());
    camera::start_camera_engine(state.clone());
    companion::start_companion_and_discovery(state.clone());
    server::start_server(state.clone());
    updater::check_for_updates_async(state.clone());

    if !silent_tray {
        // Brief pause so HTTP server binds before window opens
        std::thread::sleep(std::time::Duration::from_millis(120));
        launch_studio_window(web_port);
    }

    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cls = w!("PulseLinkStudioTrayHost");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: cls,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            cls,
            w!("PulseLink Studio"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            HWND(std::ptr::null_mut()),
            None,
            hinst,
            None,
        )
        .expect("Create tray host window failed");

        let hicon = LoadIconW(hinst, PCWSTR(1 as *const u16)).unwrap_or_default();
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: hicon,
            ..Default::default()
        };
        let tip = format!("PulseLink Studio v{APP_VERSION} — Click to open Mixer");
        for (i, ch) in tip.encode_utf16().take(127).enumerate() {
            nid.szTip[i] = ch;
        }
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND(std::ptr::null_mut()), 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}
