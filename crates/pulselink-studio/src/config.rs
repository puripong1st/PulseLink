use pulselink_dsp::{AutoDuckConfig, CueKind, MicDspConfig, MicInputMode};
use pulselink_proto::{
    DEFAULT_CHAT_PORT, DEFAULT_GAME_PORT, DEFAULT_MIC_PORT, DEFAULT_MUSIC_PORT,
    DEFAULT_RETURN_PORT, DEFAULT_WEB_PORT,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "puripong1st/PulseLink";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppRoute {
    Game,
    Chat,
    Music,
    Private,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickProfile {
    pub id: String,
    pub name_th: String,
    pub name_en: String,
    pub game_volume_pct: f32,
    pub chat_volume_pct: f32,
    #[serde(default = "default_100")]
    pub music_volume_pct: f32,
    pub mic_volume_pct: f32,
    pub app_routes: HashMap<String, AppRoute>,
    pub app_volumes_pct: HashMap<String, f32>,
    pub ducking: AutoDuckConfig,
    pub mic_dsp: MicDspConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfileRule {
    pub exe_name: String,
    pub profile_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioCueConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_cue_vol")]
    pub volume_pct: f32,
    #[serde(default = "default_true")]
    pub mute_beeps: bool,
    #[serde(default)]
    pub ptt_clicks: bool,
}

impl Default for AudioCueConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            volume_pct: 45.0,
            mute_beeps: true,
            ptt_clicks: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CameraConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub device_sym_link: String,
    #[serde(default = "default_cam_w")]
    pub width: u32,
    #[serde(default = "default_cam_h")]
    pub height: u32,
    #[serde(default = "default_cam_fps")]
    pub fps: u32,
    #[serde(default)]
    pub mirror: bool,
    #[serde(default)]
    pub privacy_muted: bool,
    #[serde(default)]
    pub privacy_hotkey_vk: u32,
    #[serde(default)]
    pub privacy_hotkey_label: String,
    #[serde(default)]
    pub lip_sync_ms: i32,
    #[serde(default)]
    pub brightness: Option<i32>,
    #[serde(default = "default_true")]
    pub exposure_auto: bool,
    #[serde(default = "default_exposure")]
    pub exposure: i32,
    #[serde(default = "default_true")]
    pub focus_auto: bool,
    #[serde(default)]
    pub focus: i32,
}

impl Default for CameraConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            device_sym_link: String::new(),
            width: 1280,
            height: 720,
            fps: 30,
            mirror: false,
            privacy_muted: false,
            privacy_hotkey_vk: 0,
            privacy_hotkey_label: String::new(),
            lip_sync_ms: 0,
            brightness: None,
            exposure_auto: true,
            exposure: -5,
            focus_auto: true,
            focus: 0,
        }
    }
}

fn default_true() -> bool {
    true
}
fn default_100() -> f32 {
    100.0
}
fn default_85() -> f32 {
    85.0
}
fn default_music_port() -> u16 {
    DEFAULT_MUSIC_PORT
}
fn default_return_port() -> u16 {
    DEFAULT_RETURN_PORT
}
fn default_cue_vol() -> f32 {
    45.0
}
fn default_cam_w() -> u32 {
    1280
}
fn default_cam_h() -> u32 {
    720
}
fn default_cam_fps() -> u32 {
    30
}
fn default_exposure() -> i32 {
    -5
}
fn default_profile_id() -> String {
    "chatting".to_string()
}
fn default_frame_ms() -> u32 {
    10
}
fn default_net_mode() -> String {
    "auto".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudioConfig {
    pub lang: String,        // "th" | "en"
    pub volume_unit: String, // "pct" | "db"
    #[serde(default)]
    pub advanced_mode: bool,
    pub target_ip: String, // "auto" or explicit IPv4
    pub game_port: u16,
    pub chat_port: u16,
    #[serde(default = "default_music_port")]
    pub music_port: u16,
    pub mic_port: u16,
    #[serde(default = "default_return_port")]
    pub return_port: u16,
    pub web_port: u16,
    pub fec_enabled: bool,
    #[serde(default = "default_net_mode")]
    pub network_mode: String, // "auto" | "lan" | "wifi"
    #[serde(default = "default_frame_ms")]
    pub frame_ms: u32, // 5 | 10 | 20 (default 10 ms matches WASAPI & RNNoise!)
    #[serde(default = "default_true")]
    pub obs_auto_standby: bool, // Sleep at ~0.00% CPU when OBS is closed; wake <10ms on PLKH
    #[serde(default = "default_true")]
    pub dtx_silence_skip: bool, // Drop redundant silent PCM after 2s digital silence
    pub auto_start: bool,
    pub game_muted: bool,
    pub chat_muted: bool,
    #[serde(default)]
    pub music_muted: bool,
    pub mic_muted: bool,
    #[serde(default = "default_true")]
    pub return_enabled: bool,
    #[serde(default)]
    pub return_muted: bool,
    pub game_volume_pct: f32,
    pub chat_volume_pct: f32,
    #[serde(default = "default_100")]
    pub music_volume_pct: f32,
    pub mic_volume_pct: f32,
    #[serde(default = "default_85")]
    pub return_volume_pct: f32,
    pub app_routes: HashMap<String, AppRoute>,
    pub app_volumes_pct: HashMap<String, f32>,
    pub mic_device_id: String,
    pub mic_mute_hotkey_vk: u32,
    pub mic_mute_hotkey_label: String,
    pub mic_dsp: MicDspConfig,
    pub ducking: AutoDuckConfig,
    pub active_profile: String,
    #[serde(default = "default_profile_id")]
    pub default_profile_id: String,
    pub profiles: Vec<QuickProfile>,
    #[serde(default)]
    pub game_profile_rules: Vec<GameProfileRule>,
    #[serde(default)]
    pub cues: AudioCueConfig,
    #[serde(default)]
    pub camera: CameraConfig,
}

fn default_profiles() -> Vec<QuickProfile> {
    let mut comp_mic = MicDspConfig::default();
    comp_mic.input_mode = MicInputMode::PushToTalk;
    comp_mic.ptt_vk = 0x4E; // N
    comp_mic.ptt_key_label = "N".to_string();
    comp_mic.apply_voice_preset("crisp");

    let mut chat_mic = MicDspConfig::default();
    chat_mic.input_mode = MicInputMode::VoiceActivity;
    chat_mic.threshold_db = -38.0;
    chat_mic.apply_voice_preset("broadcast");

    let mut music_mic = MicDspConfig::default();
    music_mic.input_mode = MicInputMode::VoiceActivity;
    music_mic.threshold_db = -36.0;
    music_mic.apply_voice_preset("broadcast");

    vec![
        QuickProfile {
            id: "competitive".to_string(),
            name_th: "เล่นเกมจริงจัง (FPS)".to_string(),
            name_en: "Competitive FPS".to_string(),
            game_volume_pct: 100.0,
            chat_volume_pct: 100.0,
            music_volume_pct: 80.0,
            mic_volume_pct: 100.0,
            app_routes: HashMap::new(),
            app_volumes_pct: HashMap::new(),
            ducking: AutoDuckConfig::default(),
            mic_dsp: comp_mic,
        },
        QuickProfile {
            id: "chatting".to_string(),
            name_th: "คุยกับแชท / สตรีมปกติ".to_string(),
            name_en: "Just Chatting".to_string(),
            game_volume_pct: 100.0,
            chat_volume_pct: 100.0,
            music_volume_pct: 100.0,
            mic_volume_pct: 100.0,
            app_routes: HashMap::new(),
            app_volumes_pct: HashMap::new(),
            ducking: AutoDuckConfig::default(),
            mic_dsp: chat_mic,
        },
        QuickProfile {
            id: "music".to_string(),
            name_th: "สตรีมชิล / เปิดเพลง".to_string(),
            name_en: "Chill & Music".to_string(),
            game_volume_pct: 85.0,
            chat_volume_pct: 100.0,
            music_volume_pct: 100.0,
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
            advanced_mode: false,
            target_ip: "auto".to_string(),
            game_port: DEFAULT_GAME_PORT,
            chat_port: DEFAULT_CHAT_PORT,
            music_port: DEFAULT_MUSIC_PORT,
            mic_port: DEFAULT_MIC_PORT,
            return_port: DEFAULT_RETURN_PORT,
            web_port: DEFAULT_WEB_PORT,
            fec_enabled: true,
            network_mode: default_net_mode(),
            frame_ms: default_frame_ms(),
            obs_auto_standby: true,
            dtx_silence_skip: true,
            auto_start: true,
            game_muted: false,
            chat_muted: false,
            music_muted: false,
            mic_muted: false,
            return_enabled: true,
            return_muted: false,
            game_volume_pct: active.game_volume_pct,
            chat_volume_pct: active.chat_volume_pct,
            music_volume_pct: active.music_volume_pct,
            mic_volume_pct: active.mic_volume_pct,
            return_volume_pct: 85.0,
            app_routes: active.app_routes,
            app_volumes_pct: active.app_volumes_pct,
            mic_device_id: String::new(),
            mic_mute_hotkey_vk: 0,
            mic_mute_hotkey_label: String::new(),
            mic_dsp: active.mic_dsp,
            ducking: active.ducking,
            active_profile: "chatting".to_string(),
            default_profile_id: "chatting".to_string(),
            profiles,
            game_profile_rules: Vec::new(), // User-defined only!
            cues: AudioCueConfig::default(),
            camera: CameraConfig::default(),
        }
    }
}

impl StudioConfig {
    pub fn config_path() -> PathBuf {
        // Keep writable user data out of the installation directory, which is
        // commonly protected when PulseLink is installed under Program Files.
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local_app_data)
                .join("PulseLink")
                .join("PulseLink.json");
        }
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("PulseLink.json")))
            .unwrap_or_else(|| PathBuf::from("PulseLink.json"))
    }

    fn legacy_config_path() -> Option<PathBuf> {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("PulseLink.json")))
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let text = std::fs::read_to_string(&path).ok().or_else(|| {
            Self::legacy_config_path()
                .filter(|legacy| legacy != &path)
                .and_then(|legacy| std::fs::read_to_string(legacy).ok())
        });
        if let Some(text) = text {
            if let Ok(mut cfg) = serde_json::from_str::<StudioConfig>(&text) {
                if cfg.profiles.is_empty() {
                    cfg.profiles = default_profiles();
                }
                if !cfg.profiles.iter().any(|p| p.id == cfg.active_profile) {
                    cfg.active_profile = cfg.profiles[0].id.clone();
                }
                if !cfg.profiles.iter().any(|p| p.id == cfg.default_profile_id) {
                    cfg.default_profile_id = cfg.active_profile.clone();
                }
                return cfg;
            }
        }
        Self::default()
    }

    pub fn normalized_frame_ms(&self) -> u32 {
        match self.frame_ms {
            5 => 5,
            20 => 20,
            _ => 10,
        }
    }

    /// Asymmetric-aware Auto-FEC: enables XOR-2 FEC whenever EITHER Gaming PC or Streaming OBS PC is on Wi-Fi!
    pub fn effective_fec(&self, detected_link: &str, obs_is_wifi: bool) -> bool {
        match self.network_mode.as_str() {
            "lan" => false,
            "wifi" => true,
            "auto" => {
                if obs_is_wifi {
                    return true;
                }
                match detected_link {
                    "lan" => false,
                    "wifi" => true,
                    _ => self.fec_enabled,
                }
            }
            _ => self.fec_enabled,
        }
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::config_path())
    }

    fn save_to(&self, path: &Path) -> Result<(), String> {
        let json =
            serde_json::to_vec_pretty(self).map_err(|e| format!("serialize settings: {e}"))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create settings folder {}: {e}", parent.display()))?;
        }
        std::fs::write(path, json)
            .map_err(|e| format!("write settings file {}: {e}", path.display()))
    }

    pub fn apply_profile(&mut self, id: &str) -> Result<bool, String> {
        let Some(p) = self.profiles.iter().find(|p| p.id == id).cloned() else {
            return Ok(false);
        };
        self.active_profile = p.id;
        self.game_volume_pct = p.game_volume_pct;
        self.chat_volume_pct = p.chat_volume_pct;
        self.music_volume_pct = p.music_volume_pct;
        self.mic_volume_pct = p.mic_volume_pct;
        self.app_routes = p.app_routes;
        self.app_volumes_pct = p.app_volumes_pct;
        self.ducking = p.ducking;
        self.mic_dsp = p.mic_dsp;
        self.save()?;
        Ok(true)
    }

    pub fn save_into_active_profile(&mut self) -> Result<(), String> {
        if let Some(p) = self
            .profiles
            .iter_mut()
            .find(|p| p.id == self.active_profile)
        {
            p.game_volume_pct = self.game_volume_pct;
            p.chat_volume_pct = self.chat_volume_pct;
            p.music_volume_pct = self.music_volume_pct;
            p.mic_volume_pct = self.mic_volume_pct;
            p.app_routes = self.app_routes.clone();
            p.app_volumes_pct = self.app_volumes_pct.clone();
            p.ducking = self.ducking.clone();
            p.mic_dsp = self.mic_dsp.clone();
        }
        self.save()
    }

    /// Create a new custom profile cloned from the current live settings.
    pub fn create_profile(&mut self, name: &str) -> Result<String, String> {
        let trimmed = name.trim();
        let label = if trimmed.is_empty() {
            "Custom Profile"
        } else {
            trimmed
        };
        let mut idx = 1u32;
        let id = loop {
            let candidate = format!("custom_{idx}");
            if !self.profiles.iter().any(|p| p.id == candidate) {
                break candidate;
            }
            idx += 1;
        };
        let prof = QuickProfile {
            id: id.clone(),
            name_th: label.to_string(),
            name_en: label.to_string(),
            game_volume_pct: self.game_volume_pct,
            chat_volume_pct: self.chat_volume_pct,
            music_volume_pct: self.music_volume_pct,
            mic_volume_pct: self.mic_volume_pct,
            app_routes: self.app_routes.clone(),
            app_volumes_pct: self.app_volumes_pct.clone(),
            ducking: self.ducking.clone(),
            mic_dsp: self.mic_dsp.clone(),
        };
        self.profiles.push(prof);
        self.active_profile = id.clone();
        self.save()?;
        Ok(id)
    }

    pub fn rename_profile(&mut self, id: &str, name: &str) -> Result<bool, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Ok(false);
        }
        if let Some(p) = self.profiles.iter_mut().find(|p| p.id == id) {
            p.name_th = trimmed.to_string();
            p.name_en = trimmed.to_string();
            self.save()?;
            return Ok(true);
        }
        Ok(false)
    }

    pub fn delete_profile(&mut self, id: &str) -> Result<bool, String> {
        if self.profiles.len() <= 1 {
            return Ok(false);
        }
        let before = self.profiles.len();
        self.profiles.retain(|p| p.id != id);
        if self.profiles.len() == before {
            return Ok(false);
        }
        self.game_profile_rules.retain(|r| r.profile_id != id);
        if self.active_profile == id {
            let next_id = self.profiles[0].id.clone();
            self.apply_profile(&next_id)?;
        }
        if self.default_profile_id == id {
            self.default_profile_id = self.profiles[0].id.clone();
        }
        self.save()?;
        Ok(true)
    }

    pub fn upsert_game_rule(&mut self, exe_name: &str, profile_id: &str) -> Result<bool, String> {
        let mut key = exe_name.trim().to_lowercase();
        if key.is_empty() || !self.profiles.iter().any(|p| p.id == profile_id) {
            return Ok(false);
        }
        if !key.ends_with(".exe") {
            key.push_str(".exe");
        }
        if let Some(existing) = self
            .game_profile_rules
            .iter_mut()
            .find(|r| r.exe_name == key)
        {
            existing.profile_id = profile_id.to_string();
        } else {
            self.game_profile_rules.push(GameProfileRule {
                exe_name: key,
                profile_id: profile_id.to_string(),
            });
        }
        self.save()?;
        Ok(true)
    }

    pub fn remove_game_rule(&mut self, exe_name: &str) -> Result<(), String> {
        let key = exe_name.trim().to_lowercase();
        self.game_profile_rules.retain(|r| r.exe_name != key);
        self.save()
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

#[derive(Debug, Clone, Serialize)]
pub struct CameraDeviceInfo {
    pub sym_link: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct CameraPropRange {
    pub supported: bool,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub default: i32,
    pub current: i32,
    pub auto: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct CameraStatus {
    pub active: bool,
    pub viewers: usize,
    pub obs_viewers: usize,
    pub actual_width: u16,
    pub actual_height: u16,
    pub actual_fps: f32,
    pub native_mjpeg: bool,
    pub last_error: String,
    pub brightness_range: CameraPropRange,
    pub exposure_range: CameraPropRange,
    pub focus_range: CameraPropRange,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct CompanionStatus {
    pub sunshine_state: String, // "running" | "stopped" | "not_installed"
    pub sunshine_label: String,
    pub lan_ip: String,
    pub hostname: String,
    pub detected_link_type: String, // "lan" | "wifi" | "unknown"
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
    pub state: String,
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
    pub running_exes: Mutex<Vec<String>>,
    pub mics: Mutex<Vec<MicDeviceInfo>>,
    pub cameras: Mutex<Vec<CameraDeviceInfo>>,
    pub camera_status: Mutex<CameraStatus>,
    pub streaming: AtomicBool,
    pub mic_test_enabled: AtomicBool,
    pub config_dirty: AtomicBool,
    pub camera_dirty: AtomicBool,
    pub config_version: AtomicU64,
    pub started_at: Instant,
    pub last_ui_poll_ms: AtomicU64,
    pub mic_mute_vk_atomic: AtomicU32,
    pub cam_privacy_vk_atomic: AtomicU32,
    pub has_game_rules_atomic: AtomicBool,
    pub obs_audio_active: AtomicBool,
    pub obs_peer_is_wifi: AtomicBool,
    pub mic_gate_open: AtomicBool,
    pub game_packets_sent: AtomicU64,
    pub chat_packets_sent: AtomicU64,
    pub music_packets_sent: AtomicU64,
    pub mic_packets_sent: AtomicU64,
    pub return_packets_recv: AtomicU64,
    pub return_active: AtomicBool,
    pub cam_dropped_frames: AtomicU64,
    pub game_peak_bits: AtomicU32,
    pub chat_peak_bits: AtomicU32,
    pub music_peak_bits: AtomicU32,
    pub mic_peak_bits: AtomicU32,
    pub return_peak_bits: AtomicU32,
    pub mic_input_db_bits: AtomicU32,
    pub mic_comp_gr_bits: AtomicU32,
    pub duck_gain_bits: AtomicU32,
    #[allow(dead_code)]
    pub rtt_ms_bits: AtomicU32,
    pub capture_mode_text: Mutex<String>,
    pub obs_peer_text: Mutex<String>,
    pub auto_profile_game: Mutex<String>,
    pub last_error: Mutex<String>,
    pub companion: Mutex<CompanionStatus>,
    pub update_info: Mutex<UpdateInfo>,
    pub icon_cache: Mutex<HashMap<String, Vec<u8>>>,
    pub cue_queue: Arc<(Mutex<VecDeque<CueKind>>, Condvar)>,
}

impl SharedState {
    pub fn new(cfg: StudioConfig) -> Arc<Self> {
        let mic_vk = cfg.mic_mute_hotkey_vk;
        let cam_vk = cfg.camera.privacy_hotkey_vk;
        let has_rules = !cfg.game_profile_rules.is_empty();
        Arc::new(Self {
            config: Mutex::new(cfg),
            apps: Mutex::new(Vec::new()),
            running_exes: Mutex::new(Vec::new()),
            mics: Mutex::new(Vec::new()),
            cameras: Mutex::new(Vec::new()),
            camera_status: Mutex::new(CameraStatus::default()),
            streaming: AtomicBool::new(false),
            mic_test_enabled: AtomicBool::new(false),
            config_dirty: AtomicBool::new(false),
            camera_dirty: AtomicBool::new(false),
            config_version: AtomicU64::new(1),
            started_at: Instant::now(),
            last_ui_poll_ms: AtomicU64::new(0),
            mic_mute_vk_atomic: AtomicU32::new(mic_vk),
            cam_privacy_vk_atomic: AtomicU32::new(cam_vk),
            has_game_rules_atomic: AtomicBool::new(has_rules),
            obs_audio_active: AtomicBool::new(false),
            obs_peer_is_wifi: AtomicBool::new(false),
            mic_gate_open: AtomicBool::new(false),
            game_packets_sent: AtomicU64::new(0),
            chat_packets_sent: AtomicU64::new(0),
            music_packets_sent: AtomicU64::new(0),
            mic_packets_sent: AtomicU64::new(0),
            return_packets_recv: AtomicU64::new(0),
            return_active: AtomicBool::new(false),
            cam_dropped_frames: AtomicU64::new(0),
            game_peak_bits: AtomicU32::new(0),
            chat_peak_bits: AtomicU32::new(0),
            music_peak_bits: AtomicU32::new(0),
            mic_peak_bits: AtomicU32::new(0),
            return_peak_bits: AtomicU32::new(0),
            mic_input_db_bits: AtomicU32::new((-60.0f32).to_bits()),
            mic_comp_gr_bits: AtomicU32::new(0),
            duck_gain_bits: AtomicU32::new(1.0f32.to_bits()),
            rtt_ms_bits: AtomicU32::new(0),
            capture_mode_text: Mutex::new("Idle".to_string()),
            obs_peer_text: Mutex::new(String::new()),
            auto_profile_game: Mutex::new(String::new()),
            last_error: Mutex::new(String::new()),
            companion: Mutex::new(CompanionStatus::default()),
            update_info: Mutex::new(UpdateInfo::default()),
            icon_cache: Mutex::new(HashMap::new()),
            cue_queue: Arc::new((Mutex::new(VecDeque::with_capacity(8)), Condvar::new())),
        })
    }

    pub fn trigger_cue(&self, kind: CueKind) {
        let should_play = {
            let c = self.config.lock().unwrap();
            if !c.cues.enabled || c.cues.volume_pct <= 0.5 {
                false
            } else {
                match kind {
                    CueKind::MicMuted
                    | CueKind::MicUnmuted
                    | CueKind::CamMuted
                    | CueKind::CamUnmuted => c.cues.mute_beeps,
                    CueKind::PttDown | CueKind::PttUp => c.cues.ptt_clicks,
                }
            }
        };
        if !should_play {
            return;
        }
        let (lock, cv) = &*self.cue_queue;
        if let Ok(mut q) = lock.lock() {
            if q.len() < 4 {
                q.push_back(kind);
                cv.notify_one();
            }
        }
    }

    /// Resolve the effective Streaming PC IP ("auto" or empty -> discovered OBS LAN peer).
    pub fn effective_target_ip(&self) -> String {
        let manual = self.config.lock().unwrap().target_ip.trim().to_string();
        if !manual.is_empty() && !manual.eq_ignore_ascii_case("auto") {
            return manual;
        }
        if let Ok(comp) = self.companion.lock() {
            if let Some(peer) = comp.discovered_obs.first() {
                return peer.ip.clone();
            }
        }
        String::new()
    }

    pub fn sync_hot_atomics_from_cfg(&self, cfg: &StudioConfig) {
        self.mic_mute_vk_atomic
            .store(cfg.mic_mute_hotkey_vk, Ordering::Relaxed);
        self.cam_privacy_vk_atomic
            .store(cfg.camera.privacy_hotkey_vk, Ordering::Relaxed);
        self.has_game_rules_atomic
            .store(!cfg.game_profile_rules.is_empty(), Ordering::Relaxed);
        self.config_version.fetch_add(1, Ordering::Release);
    }

    pub fn bump_config_version(&self) {
        self.config_version.fetch_add(1, Ordering::Release);
    }

    pub fn mark_ui_active(&self) {
        let ms = self.started_at.elapsed().as_millis() as u64;
        self.last_ui_poll_ms.store(ms.max(1), Ordering::Relaxed);
    }

    pub fn is_ui_active(&self) -> bool {
        let last = self.last_ui_poll_ms.load(Ordering::Relaxed);
        if last == 0 {
            return false;
        }
        let now = self.started_at.elapsed().as_millis() as u64;
        now.saturating_sub(last) < 6_000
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asymmetric_auto_fec_and_v20_backward_compat() {
        let mut cfg = StudioConfig::default();
        cfg.network_mode = "auto".to_string();
        // Gaming PC on LAN, OBS PC on LAN -> FEC OFF (eco)
        assert!(!cfg.effective_fec("lan", false));
        // Gaming PC on LAN, OBS PC on Wi-Fi 6 -> FEC ON automatically!
        assert!(cfg.effective_fec("lan", true));
        // Gaming PC on Wi-Fi, OBS PC on LAN -> FEC ON
        assert!(cfg.effective_fec("wifi", false));
        // Explicit LAN override -> FEC OFF
        cfg.network_mode = "lan".to_string();
        assert!(!cfg.effective_fec("wifi", true));

        // Ensure a v2.0.2 JSON config without music_port / return_port deserializes cleanly with defaults
        let v20_json = serde_json::to_string(&StudioConfig::default()).unwrap();
        let mut v: serde_json::Value = serde_json::from_str(&v20_json).unwrap();
        let obj = v.as_object_mut().unwrap();
        obj.remove("music_port");
        obj.remove("return_port");
        obj.remove("music_muted");
        obj.remove("return_enabled");
        obj.remove("return_muted");
        obj.remove("music_volume_pct");
        obj.remove("return_volume_pct");
        let parsed: StudioConfig =
            serde_json::from_value(v).expect("v2.0.2 config backward compat");
        assert_eq!(parsed.music_port, DEFAULT_MUSIC_PORT);
        assert_eq!(parsed.return_port, DEFAULT_RETURN_PORT);
        assert!(parsed.return_enabled);
        assert!((parsed.return_volume_pct - 85.0).abs() < 0.01);
    }

    #[test]
    fn test_save_reports_success_and_write_errors() {
        let cfg = StudioConfig::default();
        let base = std::env::temp_dir().join(format!("pulselink-save-test-{}", std::process::id()));
        let _ = std::fs::remove_file(&base);
        cfg.save_to(&base)
            .expect("settings should save to a writable path");
        let text = std::fs::read_to_string(&base).expect("saved settings should be readable");
        let loaded: StudioConfig =
            serde_json::from_str(&text).expect("saved settings should be valid JSON");
        assert_eq!(loaded.active_profile, cfg.active_profile);

        let blocked_path = base.join("settings.json");
        let error = cfg
            .save_to(&blocked_path)
            .expect_err("a file cannot be used as a parent directory");
        assert!(error.contains("create settings folder"));
        let _ = std::fs::remove_file(base);
    }
}
