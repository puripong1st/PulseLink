//! Moonlight / Sunshine Companion Monitor + LAN Auto-Discovery Beacon (UDP 48209).
//! Zero child-process spawns: inspects running executables from in-memory ToolHelp snapshot.

use crate::config::{DiscoveredPeer, SharedState};
use pulselink_proto::{
    decode_discovery_beacon, encode_discovery_beacon_v2, DEFAULT_DISCOVERY_PORT,
};
use std::collections::HashMap;
use std::net::UdpSocket;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::IpHelper::{GetBestInterface, GetIfEntry, MIB_IFROW};

const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
const IF_TYPE_IEEE80211: u32 = 71;

/// Pure-Win32 zero-spawn detection of whether the Gaming PC's active interface is wired LAN or Wi-Fi.
pub fn detect_link_type() -> String {
    unsafe {
        let mut if_idx = 0u32;
        // 8.8.8.8 in network byte order = 0x08080808 -> resolves default outbound interface
        if GetBestInterface(0x0808_0808, &mut if_idx) == 0 {
            let mut row = MIB_IFROW {
                dwIndex: if_idx,
                ..Default::default()
            };
            if GetIfEntry(&mut row) == 0 {
                return match row.dwType {
                    IF_TYPE_IEEE80211 => "wifi".to_string(),
                    IF_TYPE_ETHERNET_CSMACD => "lan".to_string(),
                    _ => "unknown".to_string(),
                };
            }
        }
    }
    "unknown".to_string()
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn detect_lan_ip() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "127.0.0.1".to_string()
}

pub fn detect_hostname() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Gaming-PC".to_string())
}

fn check_sunshine_status_in_memory(running_exes: &[String]) -> (String, String) {
    for exe in running_exes {
        if exe.eq_ignore_ascii_case("sunshine.exe") {
            return (
                "running".to_string(),
                "Sunshine / Moonlight Sender Active".to_string(),
            );
        }
        if exe.eq_ignore_ascii_case("apollo.exe") {
            return ("running".to_string(), "Apollo Host Active".to_string());
        }
        if exe.eq_ignore_ascii_case("moonlight-obs-sender.exe") {
            return (
                "running".to_string(),
                "Moonlight OBS Sender Active".to_string(),
            );
        }
    }
    let paths = [
        r"C:\Program Files\Sunshine\sunshine.exe",
        r"C:\Program Files\Apollo\apollo.exe",
        r"C:\Program Files\Moonlight OBS",
    ];
    if paths.iter().any(|p| std::path::Path::new(p).exists()) {
        ("stopped".to_string(), "Installed (Not Running)".to_string())
    } else {
        ("not_installed".to_string(), "Not Detected".to_string())
    }
}

pub fn restart_sunshine_service() {
    thread::spawn(|| {
        let _ = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "Start-Process sc.exe -Verb RunAs -ArgumentList 'start SunshineService'",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    });
}

pub fn start_companion_and_discovery(state: Arc<SharedState>) {
    let lan_ip = detect_lan_ip();
    let hostname = detect_hostname();
    let link_type = detect_link_type();
    if let Ok(mut comp) = state.companion.lock() {
        comp.lan_ip = lan_ip.clone();
        comp.hostname = hostname.clone();
        comp.detected_link_type = link_type.clone();
    }
    state.bump_config_version();

    // Thread 1: Zero-spawn Sunshine status monitor (sleeps longer when UI is closed)
    {
        let st = state.clone();
        let ip_c = lan_ip.clone();
        let host_c = hostname.clone();
        let link_c = link_type;
        thread::spawn(move || {
            let mut initialized = false;
            loop {
                if !initialized || st.is_ui_active() {
                    initialized = true;
                    let exes = st.running_exes.lock().unwrap().clone();
                    let (s_state, s_label) = check_sunshine_status_in_memory(&exes);
                    if let Ok(mut comp) = st.companion.lock() {
                        comp.sunshine_state = s_state;
                        comp.sunshine_label = s_label;
                        comp.lan_ip = ip_c.clone();
                        comp.hostname = host_c.clone();
                        comp.detected_link_type = link_c.clone();
                    }
                    thread::sleep(Duration::from_secs(5));
                } else {
                    // Sleep-to-Tray: zero work while gaming
                    thread::sleep(Duration::from_secs(3));
                }
            }
        });
    }

    // Thread 2: LAN Auto-Discovery UDP Beacon (broadcasts sender + discovers OBS peers)
    {
        let st = state.clone();
        let host_c = hostname;
        thread::spawn(move || {
            let sock = UdpSocket::bind(("0.0.0.0", DEFAULT_DISCOVERY_PORT))
                .or_else(|_| UdpSocket::bind("0.0.0.0:0"));
            let Ok(sock) = sock else { return };
            let _ = sock.set_broadcast(true);
            let _ = sock.set_read_timeout(Some(Duration::from_millis(800)));

            let mut peers: HashMap<String, (String, Instant)> = HashMap::new();
            let mut last_tx = Instant::now() - Duration::from_secs(10);
            let mut last_primary_ip = String::new();
            let mut rx = [0u8; 256];

            loop {
                // Quiet Wi-Fi Discovery: slow broadcast from 2s -> 8s once OBS is actively connected!
                let tx_interval = if st.obs_audio_active.load(Ordering::Relaxed) {
                    Duration::from_secs(8)
                } else {
                    Duration::from_secs(2)
                };
                if last_tx.elapsed() >= tx_interval {
                    last_tx = Instant::now();
                    let (gp, cp, mp, musp, retp, wp) = {
                        let c = st.config.lock().unwrap();
                        (
                            c.game_port,
                            c.chat_port,
                            c.mic_port,
                            c.music_port,
                            c.return_port,
                            c.web_port,
                        )
                    };
                    let link_str = st.companion.lock().unwrap().detected_link_type.clone();
                    let beacon = encode_discovery_beacon_v2(
                        "sender", &host_c, gp, cp, mp, wp, musp, retp, &link_str,
                    );
                    let _ = sock.send_to(&beacon, ("255.255.255.255", DEFAULT_DISCOVERY_PORT));
                }

                while let Ok((n, src)) = sock.recv_from(&mut rx) {
                    if let Some(b) = decode_discovery_beacon(&rx[..n]) {
                        if b.role == "obs" {
                            peers.insert(src.ip().to_string(), (b.hostname, Instant::now()));
                            if b.link_type == "wifi" {
                                if !st.obs_peer_is_wifi.swap(true, Ordering::Relaxed) {
                                    st.bump_config_version();
                                }
                            } else if b.link_type == "lan" {
                                if st.obs_peer_is_wifi.swap(false, Ordering::Relaxed) {
                                    st.bump_config_version();
                                }
                            }
                        }
                    }
                }

                peers.retain(|_, (_, ts)| ts.elapsed() < Duration::from_secs(15));
                let list: Vec<DiscoveredPeer> = peers
                    .iter()
                    .map(|(ip, (h, ts))| DiscoveredPeer {
                        hostname: h.clone(),
                        ip: ip.clone(),
                        last_seen_secs: ts.elapsed().as_secs(),
                    })
                    .collect();

                let primary_ip = list.first().map(|p| p.ip.clone()).unwrap_or_default();
                if let Ok(mut comp) = st.companion.lock() {
                    comp.discovered_obs = list;
                }
                if primary_ip != last_primary_ip {
                    last_primary_ip = primary_ip;
                    st.bump_config_version();
                }
            }
        });
    }
}
