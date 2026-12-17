use pulselink_dsp::{AutoDuckConfig, MicDspConfig, MicInputMode};
use pulselink_proto::{
    DEFAULT_CHAT_PORT, DEFAULT_GAME_PORT, DEFAULT_MIC_PORT, DEFAULT_WEB_PORT,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "puripong1st/PulseLink";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppRoute {
    Game,
    Chat,
    Private,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickProfile {
    pub id: String,
    pub name_th: String,
    pub name_en: String,
    pub game_volume_pct: f32,
    pub chat_volume_pct: f32,
    pub mic_volume_pct: f32,
    pub app_routes: HashMap<String, AppRoute>,
    pub app_volumes_pct: HashMap<String, f32>,
    pub ducking: AutoDuckConfig,
    pub mic_dsp: MicDspConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudioConfig {
    pub lang: String,        // "th" | "en"
    pub volume_unit: String, // "pct" | "db"
    pub target_ip: String,
    pub game_port: u16,
    pub chat_port: u16,
    pub mic_port: u16,
    pub web_port: u16,
    pub fec_enabled: bool,
    pub auto_start: bool,
    pub game_muted: bool,
    pub chat_muted: bool,
    pub mic_muted: bool,
    pub game_volume_pct: f32,
    pub chat_volume_pct: f32,
    pub mic_volume_pct: f32,
    pub app_routes: HashMap<String, AppRoute>,
    pub app_volumes_pct: HashMap<String, f32>,
    pub mic_device_id: String,
    pub mic_mute_hotkey_vk: u32,
    pub mic_mute_hotkey_label: String,
    pub mic_dsp: MicDspConfig,
    pub ducking: AutoDuckConfig,
    pub active_profile: String,
    pub profiles: Vec<QuickProfile>,
}

fn default_profiles() -> Vec<QuickProfile> {
    let mut comp_routes = HashMap::new();
    comp_routes.insert("discord.exe".to_string(), AppRoute::Private);
    comp_routes.insert("spotify.exe".to_string(), AppRoute::Private);

    let mut comp_mic = MicDspConfig::default();
    comp_mic.input_mode = MicInputMode::PushToTalk;
    comp_mic.ptt_vk = 0x4E; // N
    comp_mic.ptt_key_label = "N".to_string();

    let mut chat_routes = HashMap::new();
    chat_routes.insert("discord.exe".to_string(), AppRoute::Chat);

    let mut chat_mic = MicDspConfig::default();
    chat_mic.input_mode = MicInputMode::VoiceActivity;
    chat_mic.threshold_db = -38.0;

    let mut music_mic = MicDspConfig::default();
    music_mic.input_mode = MicInputMode::VoiceActivity;
    music_mic.threshold_db = -36.0;

    vec![
        QuickProfile {
            id: "competitive".to_string(),
            name_th: "เล่นเกมจริงจัง (FPS)".to_string(),
            name_en: "Competitive FPS".to_string(),
            game_volume_pct: 100.0,
            chat_volume_pct: 100.0,
            mic_volume_pct: 100.0,
            app_routes: comp_routes,
            app_volumes_pct: HashMap::new(),
            ducking: AutoDuckConfig::default(), // OFF by default
            mic_dsp: comp_mic,
        },
        QuickProfile {
            id: "chatting".to_string(),
            name_th: "คุยกับแชท / สตรีมปกติ".to_string(),
            name_en: "Just Chatting".to_string(),
            game_volume_pct: 100.0,
            chat_volume_pct: 100.0,
            mic_volume_pct: 100.0,
            app_routes: chat_routes,
            app_volumes_pct: HashMap::new(),
            ducking: AutoDuckConfig::default(), // OFF by default (user toggleable)
            mic_dsp: chat_mic,
        },
        QuickProfile {
            id: "music".to_string(),
            name_th: "สตรีมชิล / เปิดเพลง".to_string(),
            name_en: "Chill & Music".to_string(),
            game_volume_pct: 85.0,
            chat_volume_pct: 100.0,
            mic_volume_pct: 100.0,
            app_routes: HashMap::new(),
            app_volumes_pct: HashMap::new(),
            ducking: AutoDuckConfig::default(),
            mic_dsp: music_mic,
        },
    ]
}

impl Default for StudioConfig {
    fn default() -> Self {
        let profiles = default_profiles();
        let active = profiles[1].clone(); // Just Chatting default
        Self {
            lang: "th".to_string(),
            volume_unit: "pct".to_string(),
            target_ip: "192.168.1.41".to_string(),
            game_port: DEFAULT_GAME_PORT,
            chat_port: DEFAULT_CHAT_PORT,
            mic_port: DEFAULT_MIC_PORT,
            web_port: DEFAULT_WEB_PORT,
            fec_enabled: true,
            auto_start: true,
            game_muted: false,
            chat_muted: false,
            mic_muted: false,
            game_volume_pct: active.game_volume_pct,
            chat_volume_pct: active.chat_volume_pct,
            mic_volume_pct: active.mic_volume_pct,
            app_routes: active.app_routes,
            app_volumes_pct: active.app_volumes_pct,
            mic_device_id: String::new(),
            mic_mute_hotkey_vk: 0,
            mic_mute_hotkey_label: String::new(),
            mic_dsp: active.mic_dsp,
            ducking: active.ducking,
            active_profile: "chatting".to_string(),
            profiles,
        }
    }
}

impl StudioConfig {
    pub fn config_path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("PulseLink.json")))
            .unwrap_or_else(|| PathBuf::from("PulseLink.json"))
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<StudioConfig>(&text) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn apply_profile(&mut self, id: &str) -> bool {
        let Some(p) = self.profiles.iter().find(|p| p.id == id).cloned() else {
            return false;
        };
        self.active_profile = p.id;
        self.game_volume_pct = p.game_volume_pct;
        self.chat_volume_pct = p.chat_volume_pct;
        self.mic_volume_pct = p.mic_volume_pct;
        self.app_routes = p.app_routes;
        self.app_volumes_pct = p.app_volumes_pct;
        self.ducking = p.ducking;
        self.mic_dsp = p.mic_dsp;
        self.save();
        true
    }

    pub fn save_into_active_profile(&mut self) {
        if let Some(p) = self.profiles.iter_mut().find(|p| p.id == self.active_profile) {
            p.game_volume_pct = self.game_volume_pct;
            p.chat_volume_pct = self.chat_volume_pct;
            p.mic_volume_pct = self.mic_volume_pct;
            p.app_routes = self.app_routes.clone();
            p.app_volumes_pct = self.app_volumes_pct.clone();
            p.ducking = self.ducking.clone();
            p.mic_dsp = self.mic_dsp.clone();
        }
        self.save();
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioAppInfo {
    pub exe_name: String,
    pub exe_path: String,
    pub pids: Vec<u32>,
    pub is_playing: bool,
    pub has_icon: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MicDeviceInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct CompanionStatus {
    pub sunshine_state: String, // "running" | "stopped" | "not_installed"
    pub sunshine_label: String,
    pub lan_ip: String,
    pub hostname: String,
    pub discovered_obs: Vec<DiscoveredPeer>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredPeer {
    pub hostname: String,
    pub ip: String,
    pub last_seen_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub state: String, // "idle" | "checking" | "up_to_date" | "available" | "downloading" | "installing" | "error"
    pub current_version: String,
    pub latest_version: String,
    pub release_url: String,
    pub installer_url: String,
    pub sha256_url: String,
    pub message: String,
}

impl Default for UpdateInfo {
    fn default() -> Self {
        Self {
            state: "idle".to_string(),
            current_version: format!("v{APP_VERSION}"),
            latest_version: String::new(),
            release_url: format!("https://github.com/{GITHUB_REPO}/releases/latest"),
            installer_url: String::new(),
            sha256_url: String::new(),
            message: "Ready".to_string(),
        }
    }
}

pub struct SharedState {
    pub config: Mutex<StudioConfig>,
    pub apps: Mutex<Vec<AudioAppInfo>>,
    pub mics: Mutex<Vec<MicDeviceInfo>>,
    pub streaming: AtomicBool,
    pub mic_test_enabled: AtomicBool,
    pub config_dirty: AtomicBool,
    pub mic_gate_open: AtomicBool,
    pub game_packets_sent: AtomicU64,
    pub chat_packets_sent: AtomicU64,
    pub mic_packets_sent: AtomicU64,
    pub game_peak_bits: AtomicU32,
    pub chat_peak_bits: AtomicU32,
    pub mic_peak_bits: AtomicU32,
    pub mic_input_db_bits: AtomicU32,
    pub mic_comp_gr_bits: AtomicU32,
    pub duck_gain_bits: AtomicU32,
    #[allow(dead_code)]
    pub rtt_ms_bits: AtomicU32,
    pub capture_mode_text: Mutex<String>,
    pub obs_peer_text: Mutex<String>,
    pub last_error: Mutex<String>,
    pub companion: Mutex<CompanionStatus>,
    pub update_info: Mutex<UpdateInfo>,
    pub icon_cache: Mutex<HashMap<String, Vec<u8>>>,
}

impl SharedState {
    pub fn new(cfg: StudioConfig) -> Arc<Self> {
        Arc::new(Self {
            config: Mutex::new(cfg),
            apps: Mutex::new(Vec::new()),
            mics: Mutex::new(Vec::new()),
            streaming: AtomicBool::new(false),
            mic_test_enabled: AtomicBool::new(false),
            config_dirty: AtomicBool::new(false),
            mic_gate_open: AtomicBool::new(false),
            game_packets_sent: AtomicU64::new(0),
            chat_packets_sent: AtomicU64::new(0),
            mic_packets_sent: AtomicU64::new(0),
            game_peak_bits: AtomicU32::new(0),
            chat_peak_bits: AtomicU32::new(0),
            mic_peak_bits: AtomicU32::new(0),
            mic_input_db_bits: AtomicU32::new((-60.0f32).to_bits()),
            mic_comp_gr_bits: AtomicU32::new(0),
            duck_gain_bits: AtomicU32::new(1.0f32.to_bits()),
            rtt_ms_bits: AtomicU32::new(0),
            capture_mode_text: Mutex::new("Idle".to_string()),
            obs_peer_text: Mutex::new(String::new()),
            last_error: Mutex::new(String::new()),
            companion: Mutex::new(CompanionStatus::default()),
            update_info: Mutex::new(UpdateInfo::default()),
            icon_cache: Mutex::new(HashMap::new()),
        })
    }

    #[inline]
    pub fn set_f32(slot: &AtomicU32, v: f32) {
        slot.store(v.to_bits(), Ordering::Relaxed);
    }
    #[inline]
    pub fn get_f32(slot: &AtomicU32) -> f32 {
        f32::from_bits(slot.load(Ordering::Relaxed))
    }
}
