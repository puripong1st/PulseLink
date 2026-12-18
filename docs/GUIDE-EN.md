# 📖 PulseLink + Moonlight OBS Complete Dual-PC Setup Guide (English)

> [!WARNING]
> **Important — PulseLink is for Dual-PC Setups ONLY (Not for Single-PC Streaming!)**
> - **PulseLink** is engineered strictly for **2-PC setups** (Gaming PC → LAN → separate Streaming PC running OBS).
> - **If you game and stream on a Single PC:** Do **not** install PulseLink — use OBS Studio's native **`Application Audio Capture (BETA)`** source instead. See our step-by-step **[Single-PC OBS Audio Guide](SINGLE-PC-OBS-AUDIO.md)**.
> - Looking for a full comparison against OBS DistroAV (NDI 6)? Read **[PulseLink vs NDI 6](VS-NDI.md)**.

A complete step-by-step guide to pairing **Moonlight OBS (Video Only, Zero-Copy GPU Decode)** with **PulseLink (4-Bus Per-App Audio + OBS Audio Return + Pure-Rust RNNoise Mic DSP & PTT)** for buttery-smooth Dual-PC streaming with zero virtual audio cables.

---

## 🎯 Dual-PC Signal Flow

| Stream | Software | Port | Notes |
|---|---|---|---|
| **1080p60 HEVC Video** | **Moonlight OBS** | `47998–48010` | GPU NVENC video only → D3D11VA Zero-Copy decode in OBS |
| **Game Bus (Main Audio)** | **PulseLink** | `UDP 48200` | Stereo 48 kHz PCM + DTX + Asymmetric XOR-2 FEC |
| **Chat Bus (Discord / Voice)** | **PulseLink** | `UDP 48201` | Independent Stereo chat track for OBS mixer/VOD control |
| **Music / VOD Bus** | **PulseLink** | `UDP 48204` | Separate music bus (live audible, excluded from VOD Track 2) |
| **Mic Bus (Gaming PC Mic)** | **PulseLink** | `UDP 48202` | Mono 48 kHz processed by Pure-Rust RNNoise + DSP (PTT/VAD/EQ/Comp/Limiter) |
| **Audio Return (OBS → Headset)** | **PulseLink** | `UDP 48203` | `PulseLink Audio Return` OBS filter sends Alerts/TTS back to Gaming PC headphones (zero echo) |
| **LAN Auto-Discovery** | **PulseLink** | `UDP 48209` | Automatic Gaming PC ↔ OBS PC discovery on LAN |
| **OBS Control Dock & Webcam** | **PulseLink** | `TCP 48280` | 4-Tab Studio Mixer inside OBS Dock + Zero-CPU MJPEG Gaming PC Webcam (`PulseLink Camera Receiver`) |

---

## 1️⃣ One-Click Installation (`PulseLink-Setup.exe`)

1. Download **`PulseLink-Setup.exe`** from [GitHub Releases](https://github.com/puripong1st/PulseLink/releases/latest).
2. **On your Gaming PC**:
   - Run `PulseLink-Setup.exe` → choose **`Gaming PC Mode`**.
   - Installs **`PulseLinkStudio.exe`** and configures Windows Firewall (`Private + Public`) automatically.
3. **On your Streaming PC (OBS)**:
   - Close OBS Studio → run `PulseLink-Setup.exe` → choose **`Streaming PC Mode (OBS)`**.
   - Installs **`pulselink-obs.dll`** into `C:\ProgramData\obs-studio\plugins\pulselink-obs\bin\64bit\` and configures Firewall automatically.

*(Portable `.zip` users: run `Install-OBS-Plugin.bat` + `Allow-Firewall-OBS-PC.bat` on the Streaming PC, and `Allow-Firewall-Gaming-PC.bat` on the Gaming PC.)*

---

## 2️⃣ Gaming PC Setup (`PulseLink Studio`)

### 2.1 Connect Automatically (LAN Auto-Discovery)
1. Launch **PulseLink Studio**. Switch language **`TH | EN`** or volume display unit **`% | dB`** anytime in the top bar.
2. Under **LAN Connection**, click your auto-discovered OBS PC pill (or enter its IPv4 address manually, e.g. `192.168.1.41`).
3. Keep **XOR-2 FEC** enabled on Wi-Fi, enable **Auto-Start**, click **Save**, and click **Start Audio Stream**.

### 2.2 Per-App Audio Routing & Precision Faders
- Active audio apps appear automatically with their **real Windows `.exe` icons** and `LIVE` badges.
- Route each app to one of 3 destinations:
  - **`Game`**: Mixes into OBS Game Bus (`UDP 48200`).
  - **`Chat`**: Mixes into OBS Chat Bus (`UDP 48201`, e.g. Discord) so you can duck/mute teammates independently in OBS.
  - **`Private`**: Plays in your Gaming PC headphones **only** — completely excluded from OBS (ideal for copyrighted music or private calls).
- **Precision Fader Controls**:
  - Uses a natural **Logarithmic** volume curve (`50% = -12 dB`, `100% = 0.0 dB`, `200% = +6.0 dB`).
  - Hold **`Shift` + drag** or use **mouse wheel** for **`0.1%` / `0.1 dB`** micro-adjustments.
  - Click any numeric box to **type an exact value** (`73.5` or `-4.5`) and press `Enter`.
  - **Double-click** any fader to snap back to `100%` (`0.0 dB`).

### 2.3 Gaming PC Microphone, Input Modes, DSP & Mic Test
1. Select your microphone and click **Mic Test (Local Monitor)** to hear your live processed mic in your headphones while dialing settings.
2. Choose an **Input Mode**:
   - **`Push-to-Talk (PTT)`**: Default key is **`N`**. Click the key box to bind any keyboard key or **Mouse4 / Mouse5** side buttons, and tune **Release Delay (`180 ms`)**. Uses hook-free `GetAsyncKeyState` polling (**100% anti-cheat safe** for Vanguard, EAC, BattlEye).
   - **`Open Mic — Always Open`**: Continuous mic with optional **Push-to-Mute** hold key and **Toggle Mute Hotkey**.
   - **`Open Mic — Input Threshold`**: Drag the amber marker along the live `-60..0 dB` meter (or type an exact dB value) above keyboard clicks and below normal speech.
3. Tune the **0-ms Rust DSP Chain**: **80 Hz High-Pass Filter**, **3-Band EQ** (`120 Hz / 1.2 kHz / 6.5 kHz`), **Soft-Knee Compressor** (with live GR dB readout), and **Peak Limiter**.
4. **Auto-Ducking (Toggleable ON/OFF — Default OFF)**: Enable only if you want `Game` (or `Game + Chat`) to smoothly dip while speaking.

### 2.4 Sleep-to-Tray While Gaming
- Simply close the studio window (`×`) before launching your game. The WebView UI exits completely (**0.0% GPU, ~14 MB RAM, < 0.4% CPU**) while `PulseLinkStudio.exe` keeps streaming from the **System Tray**. Click the tray icon anytime to reopen.

---

## 3️⃣ Streaming PC Setup (OBS Studio 30–33+ & Moonlight OBS)

### 3.1 Set Moonlight Source to Video Only
1. Open OBS Studio → double-click **`Moonlight Source`**.
2. Recommended settings: `1920x1080`, `60 FPS`, `HEVC (H.265)`, `30 Mbps` (Wi-Fi) or `50–80 Mbps` (Ethernet), `Limited` color range, `GPU Hardware Decoding: ON`, `Latency Mode: Smooth (Buffered)`.
3. Set **Audio Channels** to **`Disabled (Video Only)`** so audio comes exclusively from PulseLink without doubling.

### 3.2 Add PulseLink Sources in OBS (1-Click Auto-Setup in v2.1!)
1. **Fastest Way (1-Click Auto-Setup):** In OBS Studio, open **`Tools → PulseLink Settings`** (native OBS-owned dark dialog, `< 1 MB` RAM) and click **`Auto-Setup OBS Sources (1-Click)`** — automatically adds `Game`, `Chat`, `Music / VOD` (with Track 2 VOD exclusion option), `Mic`, and `Webcam` without duplicates, and warns if Moonlight Source audio is still enabled!
2. **Hear OBS Alerts / TTS on your Gaming PC Headset (Audio Return):** Right-click your Alert Box / Browser Source in OBS → **`Filters`** → **`+`** → **`PulseLink Audio Return (to Gaming PC Headphones)`** (keep IP = `auto`, port `48203` — uses DTX `0%` idle CPU and Self-PID exclusion for zero echo!).

### 3.3 Embed PulseLink Mixer Inside OBS (Custom Browser Dock)
1. In OBS, open **Docks → Custom Browser Docks…**
2. Name: `PulseLink Studio` · URL: `http://<Gaming-PC-IP>:48280` (copy from PulseLink Studio).
3. Control per-app routing, volumes, profiles, and updates right inside OBS without ever alt-tabbing your game.

---

## 4️⃣ Audio/Video Sync with Moonlight

Because PulseLink delivers audio in ~10–15 ms while buffered Moonlight video arrives in ~30–45 ms:
- Open OBS **Advanced Audio Properties** → set **Sync Offset** on all PulseLink sources to **`+25` to `+40 ms`** until gunshots match muzzle flashes cleanly.

---

## 🔧 Troubleshooting

| Symptom | Fix |
|---|---|
| **No audio bars moving in OBS** | 1) Enter your Gaming PC's explicit LAN IP (e.g., `192.168.1.39`) in OBS Source properties to trigger outbound `PLKH` Public Firewall punch-through.<br>2) Run `Allow-Firewall-OBS-PC.bat` & `Allow-Firewall-Gaming-PC.bat` as Admin. |
| **Per-app exclusion doesn't separate apps** | Ensure Gaming PC runs **Windows 10 Build 20348+ (21H2/22H2) or Windows 11**. |
| **Wi-Fi audio micro-stutters** | Enable **XOR-2 FEC** in PulseLink Studio and raise OBS Source Jitter Buffer to `15 ms`. |
