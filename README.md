<div align="center">

<img src="assets/banner.svg" alt="PulseLink — Dual-PC Pro Broadcast Audio & Webcam Suite for OBS Studio and Moonlight OBS" width="100%"/>

<h1>PulseLink — Dual-PC Streaming Audio &amp; Webcam Bridge for OBS Studio</h1>
<p><strong>No Capture Card • No VoiceMeeter • No Virtual Audio Cables • Built in 100% Pure Rust (~2.4 MB)</strong></p>

[![Release](https://img.shields.io/github/v/release/puripong1st/PulseLink?style=for-the-badge&color=22c55e&label=Download)](https://github.com/puripong1st/PulseLink/releases/latest)
[![Moonlight OBS Companion](https://img.shields.io/badge/Companion_for-Moonlight_OBS-6366f1?style=for-the-badge)](https://github.com/Paragon-Tweaks/moonlight-obs)
[![Rust](https://img.shields.io/badge/Built%20with-Rust-f97316?style=for-the-badge&logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Windows-10%2F11%20x64-0284c7?style=for-the-badge&logo=windows)](https://github.com/puripong1st/PulseLink/releases/latest)
[![OBS Studio](https://img.shields.io/badge/OBS%20Studio-30%20--%2033%2B-302E31?style=for-the-badge&logo=obsstudio)](https://obsproject.com/)
[![License: MIT](https://img.shields.io/badge/License-MIT-38bdf8?style=for-the-badge)](LICENSE)

<h3>
  <a href="https://github.com/puripong1st/PulseLink/releases/latest">Download Latest Release (v2.0.2)</a>
  &nbsp;•&nbsp;
  <a href="#-why-pulselink-vs-sonobus-shadowbridge--voicemeeter-vban">Why PulseLink?</a>
  &nbsp;•&nbsp;
  <a href="#-best-used-together-moonlight-obs--pulselink">Moonlight OBS Setup</a>
  &nbsp;•&nbsp;
  <a href="docs/GUIDE-TH.md">คู่มือภาษาไทย</a>
  &nbsp;•&nbsp;
  <a href="docs/GUIDE-EN.md">English Guide</a>
</h3>

</div>

---

## ⚡ What is PulseLink? / PulseLink คืออะไร?

**English:** **PulseLink** is an ultra-lightweight, zero-virtual-cable **Dual-PC streaming audio & webcam bridge** for **OBS Studio**, built in **100% pure Rust** (`~2.4 MB` Gaming PC app + `~1.0 MB` native OBS plugin). Instead of fighting with **VoiceMeeter**, **VB-Cable / Virtual Audio Cables**, **VBAN**, **SonoBus**, or **ShadowBridge** routing chains, PulseLink captures Windows apps directly via native **WASAPI Process Loopback** into **3 independent OBS audio tracks** (`Game`, `Chat`, `Mic`) plus **Private/Blocked** apps, processes your mic with **pure-Rust RNNoise AI Noise Suppression**, bridges your **Gaming PC webcam** straight into OBS with **0% GPU**, and sleeps in the System Tray at **`0.000%` CPU off-stream / `0.129%` CPU while streaming**.

**ภาษาไทย:** **PulseLink** คือโปรแกรมส่ง **เสียง 3 แทร็ก + กล้องเว็บแคม** สำหรับสตรีม **Dual-PC เข้า OBS Studio** ที่เขียนด้วย **Rust แท้ 100%** (ไฟล์จิ๋วเพียง **`~2.4 MB`** และปลั๊กอิน OBS **`~1.0 MB`**) ออกแบบมาให้ **ง่าย จบในตัวเดียว และประหยัดพื้นที่** — **ไม่ต้องลง VoiceMeeter, ไม่ต้องลง Virtual Audio Cable, ไม่ต้องเซต Routing หลายต่อเหมือน SonoBus หรือ ShadowBridge** แยกเสียงรายโปรแกรมเข้า OBS ได้เลย (`Game`, `Chat`, `Private/ปิดไม่ให้เข้าสตรีม`), มี **AI ตัดเสียงไมค์ (RNNoise)**, เชื่อม **กล้องเว็บแคมจากเครื่องเล่นเกมเข้า OBS** (ไฟกล้องดับเองตอนซ่อนใน OBS) และพับลง System Tray กิน **GPU 0.0% / RAM ~22 MB / CPU 0.00–0.13%**

---

## 🆚 Why PulseLink? (vs SonoBus, ShadowBridge & VoiceMeeter + VBAN)

Most Dual-PC streamers without a capture card end up stacking **2–4 separate tools** (e.g., **VoiceMeeter Banana/Potato** + **VB-Cable** + **VBAN** + **SonoBus** or **ShadowBridge** + separate webcam streaming software) just to get clean Game, Discord, Mic, and Webcam feeds into OBS. Each extra virtual audio driver adds buffer latency, crackle/drift risk, and hours of troubleshooting.

**ทำไมต้องใช้ PulseLink แทน SonoBus / ShadowBridge / VoiceMeeter + VBAN?** เพราะ PulseLink ตัดความยุ่งยากทั้งหมดออก — **ไม่ต้องลง VoiceMeeter, ไม่ต้องลงสายเสียงเสมือน (Virtual Cable), ไม่ต้องมานั่งจูน Routing ทีละช่อง** แค่รันตัวติดตั้งเดียวแล้วเปิด OBS ก็ใช้งานได้ทันที ประหยัดพื้นที่ดิสก์และไม่กินสเปคทั้ง 2 เครื่อง:

| Capability / ความสามารถ | **PulseLink (v2.0.2)** | **SonoBus** | **ShadowBridge** | **VoiceMeeter + VBAN / Virtual Cables** |
|---|---|---|---|---|
| **Requires VoiceMeeter / Virtual Audio Cables?** | **No (Zero virtual drivers)** | Usually required for per-app routing | Often paired with virtual routing | **Yes (Core dependency)** |
| **Per-App Audio Separation (`Game` / `Chat` / `Private`)** | **Built-in (Native WASAPI Loopback)** | No (captures device/mix only) | Limited / requires extra routing | Requires virtual cables + Windows routing |
| **Native OBS Studio Plugin (Direct Sources)** | **Yes** (`Audio` + `Camera` + `Tools` menu) | VST plugin / external routing | Virtual audio bridge | Separate VBAN Receptor / OBS plugin |
| **3 Independent OBS Audio Tracks (`Game` / `Chat` / `Mic`)** | **Built-in out of the box** | Manual multi-group setup | Manual setup | Complex A1–A5 / B1–B3 bus routing |
| **Built-in Gaming PC Webcam → OBS Bridge** | **Yes** (Zero-CPU MJPEG + Auto-LED-Off) | No (Audio only) | No (Audio only) | No (Audio only) |
| **Built-in AI Mic Noise Suppression (RNNoise) + Presets** | **Yes** (Pure-Rust 48 kHz + PTT/VAD) | No (use external VST) | No | Basic gate only (no RNNoise) |
| **LAN Auto-Discovery & Wi-Fi Packet Loss Protection** | **Auto-Discover + XOR-2 FEC + DTX** | Manual group/peer connect | Manual IP/setup | Manual static IP (no built-in FEC) |
| **Install Footprint / Disk Space** | **`~2.4 MB` EXE + `~1.0 MB` DLL** | ~30–60 MB | ~20–50 MB | ~50–150 MB + kernel audio drivers |
| **Gaming PC Resource Usage (Active Stream)** | **`0.13%` CPU (`0.00%` standby) • `0%` GPU • `~22 MB` RAM** | ~1–4% CPU + virtual driver overhead | ~1–3% CPU | ~1–5% CPU + crackle/buffer tuning |
| **Built-in OBS Diagnostics, Test Tone & 1-Click Updater** | **Yes (`OBS → Tools → PulseLink Settings`)** | No | No | No |

> **Summary / สรุปสั้นๆ:**
> - **Zero Virtual Cable Hell:** No audio device hijacking, no broken Windows default playback devices, no sample-rate mismatch crackles.
> - **Real & Lightweight:** Single native Rust executable (`~2.4 MB`), zero Electron/Chromium bloat, zero GPU usage while gaming.
> - **All-in-One Dual-PC Companion:** Per-app 3-bus audio + RNNoise mic + Gaming PC webcam + OBS Tools diagnostics & SHA-256 self-updater in one tiny package.

---

## 🤝 Best Used Together: Moonlight OBS + PulseLink

Looking for the **ultimate zero-capture-card Dual-PC streaming stack**? Pair **PulseLink** with **[Moonlight OBS (`Paragon-Tweaks/moonlight-obs`)](https://github.com/Paragon-Tweaks/moonlight-obs)** by **[@Paragon-Tweaks](https://github.com/Paragon-Tweaks)** and **Sunshine / Apollo**!

**สูตรสตรีม Dual-PC ไร้แคปเจอร์การ์ดที่ลื่นและง่ายที่สุด:** ใช้ **ภาพ** จาก **[Moonlight OBS](https://github.com/Paragon-Tweaks/moonlight-obs)** (ผลงานคุณภาพจาก **[@Paragon-Tweaks](https://github.com/Paragon-Tweaks)**) คู่กับ **เสียง 3 แทร็ก + กล้องเว็บแคม** จาก **PulseLink** เพื่อแยกหน้าที่กันทำงานอย่างสมบูรณ์แบบ:

| Layer / หน้าที่ | Recommended Tool / โปรแกรมที่แนะนำ | Role / การทำงาน |
|---|---|---|
| **Gameplay Video (4K / 120–240 FPS)** | **[Moonlight OBS](https://github.com/Paragon-Tweaks/moonlight-obs)** + Sunshine/Apollo | Hardware-accelerated D3D11VA Zero-Copy HEVC/AV1 video into OBS (**set Audio Channels = `Disabled`**) |
| **3-Bus Per-App Audio (`Game` / `Chat` / `Mic`)** | **PulseLink (`PulseLink Audio Receiver`)** | Native 48 kHz PCM + XOR-2 FEC + DTX, per-app Private Mute (Spotify/Discord stays in headphones, hidden from VOD/stream) |
| **Gaming PC Webcam Feed** | **PulseLink (`PulseLink Camera Receiver`)** | Zero-CPU MJPEG webcam bridge over TCP `:48280` with automatic hardware LED-off when hidden in OBS |
| **Live Control & Diagnostics inside OBS** | **PulseLink Studio Dock + `OBS → Tools → PulseLink Settings`** | Adjust app volumes/mutes from an OBS Dock & run 1-click LAN/RTT/Firewall checks + plugin updates from OBS Tools |

> Huge shoutout to **[@Paragon-Tweaks](https://github.com/Paragon-Tweaks)** for building **[moonlight-obs](https://github.com/Paragon-Tweaks/moonlight-obs)** — PulseLink is built specifically to be its zero-overhead audio & webcam companion so Dual-PC streamers never need a capture card or VoiceMeeter again.

---

## ✨ Key Features / ฟีเจอร์เด่น

| Feature / ฟีเจอร์ | Details / รายละเอียด |
|---|---|
| **Clean 4-Tab Studio UI + Advanced Toggle** | Focused **`Mixer & Apps` \| `Mic` \| `Camera` \| `Setup`** tabs + auto-hiding 3-step checklist + **Advanced Mode** switch tucking EQ/Compressor/Ports away for effortless daily use. |
| **Gaming PC Webcam → OBS Bridge** | Native **`PulseLink Camera Receiver`** OBS source (zero-CPU MJPEG passthrough over `:48280`, LAN auto-discovery, Mirror, Privacy Mute hotkey, hardware **auto-LED-off** when hidden in OBS, Brightness/Exposure/Focus & Lip-Sync offset). |
| **3-Bus Per-App WASAPI Router** | Route any running app (with its **real `.exe` icon**) to **Game (`48200`)**, **Chat (`48201`)**, or **Private (Blocked from OBS)** — still audible in Gaming PC headphones. |
| **1-Click Voice Presets + Pure-Rust RNNoise** | Pick **`Natural` / `Broadcast Warm` / `Crisp Vocal`** + toggle **AI Noise Suppression (RNNoise 48 kHz, ~0.3% CPU)** + anti-cheat-safe PTT (`N` / `Mouse4-5`), Input Threshold, and **Mic Test**. |
| **Custom Profiles + User Game Binding & Cues** | Create/rename/delete custom profiles, bind specific game `.exe` files yourself (auto-reverts on exit), get **local-only headphone audio cues** (never leaked to OBS), and control everything from the **System Tray right-click menu**. |
| **OBS `Tools → PulseLink Settings` (Zero-Idle)** | Native OBS Tools menu entry with **0% idle overhead** (on-demand Obsidian Dark TH/EN panel): 1-click **LAN/UDP/TCP/Firewall Diagnostics** with real Ping RTT, **Live Source Monitor** (Packet Loss / FEC / Camera FPS), **OBS Audio Test Tone**, and **1-click SHA-256 OBS Plugin Self-Updater**. |
| **LAN Auto-Discovery + Firewall Punch** | Defaults to `auto` IP discovery (`UDP 48209`) and uses outbound `PLKH` heartbeats + **XOR-2 FEC** to punch through Windows Public Wi-Fi Firewalls cleanly. |
| **Moonlight Companion & OBS Dock** | Live Sunshine/Moonlight host status + PIN Pair shortcut + pin the exact same **Sarabun TH/EN** Studio UI right inside **OBS Custom Browser Dock** (`:48280`). |
| **SHA-256 Self-Updater** | Both `PulseLinkStudio.exe` and `pulselink-obs.dll` verify `SHA256SUMS.txt` via Windows BCrypt before applying updates. |

---

## ⚡ Performance Benchmarks (v1.0 → v2.0.0 → v2.0.1 / v2.0.2 Ultra-Eco)

Measured live on Windows x64 while running **48 kHz PCM + Auto-Wi-Fi FEC** in Sleep-to-Tray mode:

| Metric / ตัวชี้วัด | v1.0 (Pre-Opt) | v2.0.0 (5 ms Opt) | v2.0.1 / v2.0.2 (Ultra-Eco 10 ms + DTX) | Improvement / ผลลัพธ์ |
|---|---|---|---|---|
| **Tray CPU — OBS Standby (Off-Stream)** | `26.56%` of 1 core (`1.66%` total) | `4.99%` of 1 core (`0.31%` total) | **`0.00%`** of 1 core (**`0.000%` total**) | **0.000% CPU while off-stream** (wakes <10 ms on OBS open) |
| **Tray CPU — OBS Connected (Active Audio)** | `26.56%` of 1 core (`1.66%` total) | `4.99%` of 1 core (`0.31%` total) | **`2.06%`** of 1 core (**`0.129%` total**) | **12.9× lower CPU** (10 ms native WASAPI + DTX + Kernel Timer) |
| **RAM / GPU (Sleep-to-Tray)** | `23.4 MB` / `0% GPU` | `22.9 MB` / `0.0% GPU` | **`22.1–23.0 MB` / `0.0% GPU`** | Zero GPU usage while gaming |
| **OBS Tools Panel Idle Overhead** | N/A | N/A | **`0.00%` CPU / 0 extra threads** when closed | On-demand server auto-exits ~1.2 s after closing window |
| **HTTP Thread Spawns & `TIME_WAIT` Sockets** | ~375 threads/min (`Connection: close`) | 1 persistent socket | **1 persistent socket** (HTTP/1.1 `keep-alive`) | **~100× fewer thread/socket churn** |
| **Background Process Spawns (`tasklist.exe`)** | Spawns every 5 s | 0 spawns | **0 spawns** (in-memory + Win32 IP Helper) | Zero Defender/EDR micro-stutters |
| **Streaming PC OBS Heap Churn (Audio + Cam)** | 600 alloc/s + `220–500 MB/s` (Cam) | 0 alloc/frame | **0 alloc/frame** (`pop_frame_into` + `decode_into` + SIMD) | Zero per-frame heap churn on 8 GB laptop |

---

## ⬇️ Download / ดาวน์โหลด

Get the latest builds from **[GitHub Releases](https://github.com/puripong1st/PulseLink/releases/latest)**:

| Asset | Size | Purpose / การใช้งาน |
|---|---|---|
| **`PulseLink-Setup.exe`** | ~2.7 MB | **Recommended Windows Installer** — choose **Gaming PC Mode**, **Streaming PC (OBS) Mode**, or **Both** + automatic Firewall setup (`Private + Public`) |
| **`PulseLink-v2.0.2-Windows-x64.zip`** | ~1.5 MB | Portable bundle (`PulseLinkStudio.exe`, `pulselink-obs.dll`, `.bat` helpers, TH/EN guides) |
| **`PulseLinkStudio.exe`** | ~2.4 MB | Standalone Gaming PC app (embedded Sarabun offline fonts, 4-tab TH/EN UI, RNNoise, Webcam Bridge) |
| **`pulselink-obs.dll`** | ~1.0 MB | Native OBS Studio 30 / 31 / 32 / 33+ audio, camera & Tools Settings/Updater plugin |
| **`SHA256SUMS.txt`** | <1 KB | Cryptographic checksums verified automatically by both built-in self-updaters |

> **System Requirements / ความต้องการระบบ:**
> - **Gaming PC:** Windows 10 (Build 20348 / 21H2 / 22H2+) or Windows 11 x64 *(for per-app WASAPI Process Loopback)*
> - **Streaming PC:** Windows 10/11 x64 + OBS Studio 30–33+

---

## 🔌 Architecture

```text
[Gaming PC — PulseLinkStudio.exe (Rust v2.0.2 • ~2.4 MB • Sleep-to-Tray: 0% GPU, ~22 MB RAM)]
  ├── Per-App WASAPI Router (Game :48200 / Chat :48201 / Private • Self-PID Excluded)
  ├── Pro Mic DSP + Pure-Rust RNNoise + 1-Click Presets + PTT/VAD + Local Cues (:48202)
  ├── Zero-CPU Media Foundation MJPEG Webcam Bridge + Auto-LED-Off (:48280/stream/cam)
  ├── LAN Auto-Discovery Beacon (:48209), User Game Auto-Profiles & Moonlight Companion
  └── Embedded 4-Tab Sarabun TH/EN Studio UI (:48280 -> Desktop App & OBS Dock)
                                         │
      48 kHz 5/10/20 ms PCM + DTX + XOR-2 FEC (UDP)  &  PLKC MJPEG Stream (TCP :48280)
                                         ▼
[Streaming PC — OBS Studio 30–33+ + pulselink-obs.dll (Native Rust Plugin v2.0.2 • ~1.0 MB)]
  ├── Moonlight Source (by @Paragon-Tweaks — Video Only, D3D11VA Zero-Copy HEVC/AV1)
  ├── PulseLink Audio Receiver — Game Bus  (UDP 48200)
  ├── PulseLink Audio Receiver — Chat Bus  (UDP 48201)
  ├── PulseLink Audio Receiver — Mic Bus   (UDP 48202)
  ├── PulseLink Camera Receiver — Gaming PC Webcam (TCP :48280, Auto-Discover IP)
  └── OBS Tools → PulseLink Settings (On-Demand Diagnostics, Test Tone & SHA-256 Updater)
```

---

## 🚀 Quick Start / เริ่มใช้งานด่วน

1. **Detailed Thai Guide:** [docs/GUIDE-TH.md](docs/GUIDE-TH.md)
2. **Detailed English Guide:** [docs/GUIDE-EN.md](docs/GUIDE-EN.md)

**TL;DR (3 Steps):**
1. Run **`PulseLink-Setup.exe`** on Gaming PC (`Gaming PC Mode`) and on Streaming PC (`Streaming PC Mode`).
2. In OBS: set **[Moonlight Source](https://github.com/Paragon-Tweaks/moonlight-obs) → Audio Channels = `Disabled (Video Only)`**, then add **`PulseLink Audio Receiver`** sources (`Game Bus`, optional `Chat Bus`, `Gaming PC Mic`) and **`PulseLink Camera Receiver`** with Gaming PC IP = `auto`.
3. In OBS: open **`Tools → PulseLink Settings`** to run a 1-click connection/Firewall test & audio test tone, and optionally pin `http://<Gaming-PC-IP>:48280` in **Docks → Custom Browser Docks…** for live per-app volume control!

---

## ❓ Frequently Asked Questions (FAQ)

### How do I send Dual-PC audio to OBS without a capture card or VoiceMeeter?
Install **`PulseLink-Setup.exe`** on both PCs. PulseLink uses native Windows **WASAPI Process Loopback** on your Gaming PC to separate apps (`Game`, `Chat`, `Private`) and streams 48 kHz PCM over LAN directly into OBS via `pulselink-obs.dll` — no capture card, no VoiceMeeter, and no Virtual Audio Cables required.

### How is PulseLink different from SonoBus, ShadowBridge, or VBAN?
SonoBus, ShadowBridge, and VBAN only move audio streams and typically still require **VoiceMeeter or Virtual Audio Cables** if you want to split Discord, Spotify, Game, and Mic into separate OBS tracks. PulseLink handles **per-app audio splitting, RNNoise AI mic cleanup, Gaming PC webcam bridging, LAN auto-discovery, XOR-2 packet-loss recovery, and OBS diagnostics** natively in a single `~2.4 MB` Rust app.

### Does PulseLink work with Moonlight OBS (`Paragon-Tweaks/moonlight-obs`) and Sunshine / Apollo?
Yes! PulseLink was engineered specifically as a companion for **[Paragon-Tweaks/moonlight-obs](https://github.com/Paragon-Tweaks/moonlight-obs)**. Disable audio on the Moonlight Source in OBS so Moonlight focuses 100% on zero-copy D3D11VA video, while PulseLink delivers separated `Game` / `Chat` / `Mic` tracks and your Gaming PC webcam.

### Will PulseLink reduce FPS or trigger game anti-cheat?
No. PulseLink runs at **`0.0%` GPU**, **`~22 MB` RAM**, and **`0.13%` total CPU** (`0.000%` when OBS is closed). It never injects into game processes — it uses standard documented Windows WASAPI audio loopback and non-hook `GetAsyncKeyState` polling for Push-to-Talk.

### Can I update the OBS plugin without reinstalling everything?
Yes. In OBS Studio, click **`Tools → PulseLink Settings`** and press **Check Updates**. PulseLink verifies the new `pulselink-obs.dll` against GitHub's `SHA256SUMS.txt`, safely closes OBS, swaps the plugin, and relaunches OBS automatically.

---

## 🛠 Build from Source

```powershell
git clone https://github.com/puripong1st/PulseLink.git
cd PulseLink
cargo test --workspace
cargo build --release --workspace
```

---

## 📂 Excluded from Git Repository (`.gitignore`)
- `target/` — Rust build cache
- `dist/` & `release-assets/` — compiled `.exe` / `.dll` / `.zip` deliverables (distributed via **[GitHub Releases](https://github.com/puripong1st/PulseLink/releases)**)
- `PulseLink.json`, `*.log`, `*.bak`, `*.pdb` — personal runtime settings & debug artifacts

---

## 📄 License

[MIT License](LICENSE) — Built for low-latency Dual-PC streamers.
