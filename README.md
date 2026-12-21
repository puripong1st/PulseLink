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
  <a href="https://github.com/puripong1st/PulseLink/releases/latest">Download Latest Release (v2.1.1)</a>
  &nbsp;•&nbsp;
  <a href="#-why-pulselink-vs-sonobus-shadowbridge--voicemeeter-vban">Why PulseLink?</a>
  &nbsp;•&nbsp;
  <a href="docs/VS-NDI.md">PulseLink vs NDI 6</a>
  &nbsp;•&nbsp;
  <a href="docs/SINGLE-PC-OBS-AUDIO.md">Single-PC Guide</a>
  &nbsp;•&nbsp;
  <a href="#-best-used-together-moonlight-obs--pulselink">Moonlight OBS Setup</a>
  &nbsp;•&nbsp;
  <a href="docs/GUIDE-TH.md">คู่มือภาษาไทย</a>
  &nbsp;•&nbsp;
  <a href="docs/GUIDE-EN.md">English Guide</a>
</h3>

</div>

---

> [!WARNING]
> **Dual-PC ONLY / รองรับเฉพาะระบบ 2 เครื่อง (Dual-PC) เท่านั้น!**
> - **English:** PulseLink is designed **exclusively for Dual-PC setups** (1 Gaming PC sending audio/webcam over LAN to 1 separate Streaming PC running OBS). **Do NOT install PulseLink if you game and stream on a single PC** — use OBS Studio's built-in **`Application Audio Capture (BETA)`** instead: see **[Single-PC OBS Audio Guide](docs/SINGLE-PC-OBS-AUDIO.md)**.
> - **ภาษาไทย:** โปรแกรมนี้ **รองรับเฉพาะ Dual-PC (เครื่องที่ 1 เล่นเกม + เครื่องที่ 2 ยิงสตรีม OBS) เท่านั้น** ไม่รองรับการใช้บนคอมเครื่องเดียวที่ทั้งเล่นเกมและยิงสตรีมในเครื่องเดียวกัน! หากใช้คอมเครื่องเดียวและต้องการแยกเสียงรายโปรแกรมเข้า OBS ให้ใช้ฟีเจอร์ **`Application Audio Capture (BETA)`** ที่มีอยู่ใน OBS ได้เลยโดยไม่ต้องลง PulseLink — อ่านวิธีทำทีละขั้นตอนได้ที่ **[คู่มือแยกเสียงเข้า OBS สำหรับคอมเครื่องเดียว](docs/SINGLE-PC-OBS-AUDIO.md)**

## ⚡ What is PulseLink? / PulseLink คืออะไร?

**English:** **PulseLink** is an ultra-lightweight, zero-virtual-cable **Dual-PC streaming audio & webcam bridge** for **OBS Studio**, built in **100% pure Rust** (`~2.4 MB` Gaming PC app + `~1.0 MB` native OBS plugin). Instead of fighting with **VoiceMeeter**, **VB-Cable / Virtual Audio Cables**, **VBAN**, **SonoBus**, **ShadowBridge**, or heavy **NDI** chains, PulseLink captures Windows apps directly via native **WASAPI Process Loopback** into **4 independent OBS audio tracks** (`Game`, `Chat`, `Music / VOD`, `Mic`) plus **Private/Blocked** apps, returns **OBS Alerts / TTS** straight to your Gaming PC headphones with **zero echo** (`Self-PID Exclusion` + DTX), processes your mic with **pure-Rust RNNoise AI Noise Suppression**, bridges your **Gaming PC webcam** straight into OBS with **0% GPU**, includes a **Native OBS-Owned Dark Settings Dialog** (1-click OBS source setup + Moonlight check + A/V sync + SHA-256 updater), and sleeps in the System Tray at **`0.000%` CPU off-stream / `0.13%` CPU while streaming**.

**ภาษาไทย:** **PulseLink** คือโปรแกรมส่ง **เสียง 4 แทร็ก + ส่งเสียง Alerts จาก OBS กลับเข้าหูฟังเกม + กล้องเว็บแคม** สำหรับสตรีม **Dual-PC เข้า OBS Studio** ที่เขียนด้วย **Rust แท้ 100%** (ไฟล์จิ๋วเพียง **`~2.4 MB`** และปลั๊กอิน OBS **`~1.0 MB`**) ออกแบบมาให้ **ง่าย จบในตัวเดียว และเบากว่า NDI / VoiceMeeter / SonoBus หลายเท่า** — **ไม่ต้องลง VoiceMeeter, ไม่ต้องลง Virtual Audio Cable** แยกเสียงรายโปรแกรมเข้า OBS ได้เลย (`Game`, `Chat`, `Music / VOD`, `Private/ปิดไม่ให้เข้าสตรีม`), มี **Audio Return** ส่งเสียงแจ้งเตือน/โดเนทจาก OBS กลับหูฟังเครื่องเกมแบบไม่สะท้อน, มี **AI ตัดเสียงไมค์ (RNNoise)**, เชื่อม **กล้องเว็บแคมจากเครื่องเกมเข้า OBS** (ไฟกล้องดับเอง + คืน RAM อัตโนมัติ), มีหน้าต่าง **Native OBS Settings (สไตล์ Moonlight OBS, กิน RAM < 1 MB)** พร้อมปุ่มสร้าง Source ครบชุดใน 1 คลิก และพับลง System Tray กิน **GPU 0.0% / RAM ~25 MB / CPU 0.00–0.13%**

---

## 🆚 Why PulseLink? (vs SonoBus, ShadowBridge & VoiceMeeter + VBAN)

Most Dual-PC streamers without a capture card end up stacking **2–4 separate tools** (e.g., **VoiceMeeter Banana/Potato** + **VB-Cable** + **VBAN** + **SonoBus** or **ShadowBridge** + separate webcam streaming software) just to get clean Game, Discord, Mic, and Webcam feeds into OBS. Each extra virtual audio driver adds buffer latency, crackle/drift risk, and hours of troubleshooting.

**ทำไมต้องใช้ PulseLink แทน SonoBus / ShadowBridge / VoiceMeeter + VBAN?** เพราะ PulseLink ตัดความยุ่งยากทั้งหมดออก — **ไม่ต้องลง VoiceMeeter, ไม่ต้องลงสายเสียงเสมือน (Virtual Cable), ไม่ต้องมานั่งจูน Routing ทีละช่อง** แค่รันตัวติดตั้งเดียวแล้วเปิด OBS ก็ใช้งานได้ทันที ประหยัดพื้นที่ดิสก์และไม่กินสเปคทั้ง 2 เครื่อง:

| Capability / ความสามารถ | **PulseLink (v2.1.1)** | **SonoBus** | **DistroAV (NDI 6)** | **VoiceMeeter + VBAN / Virtual Cables** |
|---|---|---|---|---|
| **Requires VoiceMeeter / Virtual Audio Cables?** | **No (Zero virtual drivers)** | Usually required for per-app routing | Required for per-app split (unless full OBS on Gaming PC) | **Yes (Core dependency)** |
| **Per-App Audio Separation (`Game` / `Chat` / `Music VOD` / `Private`)** | **Built-in (Native WASAPI Loopback)** | No (captures device/mix only) | No in NDI Screen Capture HX (1 mixed bus only) | Requires virtual cables + Windows routing |
| **OBS Alerts Audio Return (OBS → Gaming PC Headset)** | **Built-in Filter (`UDP 48203`, DTX 0% idle, Zero Echo)** | Manual 2-way group | Separate NDI Output + NDI Studio Monitor | Extra VBAN receptor routing |
| **Native OBS Studio Plugin + 1-Click Auto-Setup** | **Yes** (`Audio` + `Return Filter` + `Camera` + Native Settings Dialog) | VST plugin / external routing | DistroAV + NDI 6 Runtime (~250–400 MB) | Separate VBAN Receptor / OBS plugin |
| **4 Independent OBS Audio Tracks (`Game` / `Chat` / `Music VOD` / `Mic`)** | **Built-in + 1-Click VOD Track 2 Exclude** | Manual multi-group setup | Manual multi-source setup | Complex A1–A5 / B1–B3 bus routing |
| **Built-in Gaming PC Webcam → OBS Bridge** | **Yes** (Zero-GPU MJPEG + Latest-Frame Drop + Auto-LED-Off + Idle RAM Free) | No (Audio only) | Separate NDI Webcam / high bandwidth | No (Audio only) |
| **Built-in AI Mic Noise Suppression (RNNoise) + Presets** | **Yes** (Pure-Rust 48 kHz + PTT/VAD) | No (use external VST) | No | Basic gate only (no RNNoise) |
| **Asymmetric LAN ↔ Wi-Fi Auto-FEC & Packet Loss Protection** | **Auto-Discover + Asymmetric XOR-2 FEC + DTX** | Manual group/peer connect | Sensitive to Wi-Fi / Win11 RUDP drops | Manual static IP (no built-in FEC) |
| **Install Footprint / Disk Space** | **`~2.4 MB` EXE + `~1.0 MB` DLL** | ~30–60 MB | ~250–600 MB (NDI 6 Runtime + Tools) | ~50–150 MB + kernel audio drivers |
| **Gaming PC Resource Usage (Active Stream)** | **`0.13%` CPU (`0.000%` standby) • `0%` GPU • `~25 MB` RAM** | ~1–4% CPU + virtual driver overhead | ~15–30% CPU (OBS+NDI) / ~3% (HX no split) | ~1–5% CPU + crackle/buffer tuning |
| **Native OBS Settings Dialog, Moonlight Check & SHA-256 Updater** | **Yes (`OBS → Tools → PulseLink Settings`, `< 1 MB` RAM)** | No | No | No |

> **Summary / สรุปสั้นๆ:**
> - **Zero Virtual Cable Hell:** No audio device hijacking, no broken Windows default playback devices, no sample-rate mismatch crackles.
> - **Real & Lightweight:** Single native Rust executable (`~2.4 MB`), zero Electron/Chromium bloat, zero GPU usage while gaming.
> - **All-in-One Dual-PC Companion:** Per-app 4-bus audio + OBS Audio Return + RNNoise mic + Gaming PC webcam + Native OBS Dark Settings Dialog (`< 1 MB` RAM) in one tiny package.
> - **Want the full technical showdown vs OBS DistroAV (NDI 6)?** Read **[docs/VS-NDI.md](docs/VS-NDI.md)** — complete CPU/GPU/RAM/Wi-Fi 6 benchmarks, honest pros & cons of both stacks, and real-world Dual-PC bottleneck analysis!

---

## 🤝 Best Used Together: Moonlight OBS + PulseLink

Looking for the **ultimate zero-capture-card Dual-PC streaming stack**? Pair **PulseLink** with **[Moonlight OBS (`Paragon-Tweaks/moonlight-obs`)](https://github.com/Paragon-Tweaks/moonlight-obs)** by **[@Paragon-Tweaks](https://github.com/Paragon-Tweaks)** and **Sunshine / Apollo**!

**สูตรสตรีม Dual-PC ไร้แคปเจอร์การ์ดที่ลื่นและง่ายที่สุด:** ใช้ **ภาพ** จาก **[Moonlight OBS](https://github.com/Paragon-Tweaks/moonlight-obs)** (ผลงานคุณภาพจาก **[@Paragon-Tweaks](https://github.com/Paragon-Tweaks)**) คู่กับ **เสียง 3 แทร็ก + กล้องเว็บแคม** จาก **PulseLink** เพื่อแยกหน้าที่กันทำงานอย่างสมบูรณ์แบบ:

| Layer / หน้าที่ | Recommended Tool / โปรแกรมที่แนะนำ | Role / การทำงาน |
|---|---|---|
| **Gameplay Video (4K / 120–240 FPS)** | **[Moonlight OBS](https://github.com/Paragon-Tweaks/moonlight-obs)** + Sunshine/Apollo | Hardware-accelerated D3D11VA Zero-Copy HEVC/AV1 video into OBS (**set Audio Channels = `Disabled`**) |
| **4-Bus Per-App Audio (`Game` / `Chat` / `Music VOD` / `Mic`)** | **PulseLink (`PulseLink Audio Receiver`)** | Native 48 kHz PCM + Asymmetric XOR-2 FEC + DTX, per-app Music VOD separation & Private Mute |
| **OBS Alerts → Gaming PC Headset Return** | **PulseLink (`PulseLink Audio Return` Filter)** | Zero-thread OBS Audio Filter (`UDP 48203`) with 1.5s DTX (`0%` idle) + Self-PID zero-echo playback on Gaming PC |
| **Gaming PC Webcam Feed** | **PulseLink (`PulseLink Camera Receiver`)** | Zero-GPU MJPEG webcam bridge (`:48280`) with Latest-Frame Drop, Wi-Fi Eco 720p30, Auto-LED-Off & idle RAM release |
| **Native OBS Settings & 1-Click Auto-Setup** | **`OBS → Tools → PulseLink Settings` (Native Win32 Dialog)** | Instant `< 5 ms` / `< 1 MB` RAM OBS-owned dark dialog (no Edge/HTTP): 1-click Auto-Setup, Moonlight Audio check, A/V Sync & SHA-256 updater |

> Huge shoutout to **[@Paragon-Tweaks](https://github.com/Paragon-Tweaks)** for building **[moonlight-obs](https://github.com/Paragon-Tweaks/moonlight-obs)** — PulseLink is built specifically to be its zero-overhead audio & webcam companion so Dual-PC streamers never need a capture card or VoiceMeeter again.

---

## ✨ Key Features / ฟีเจอร์เด่น

| Feature / ฟีเจอร์ | Details / รายละเอียด |
|---|---|
| **Clean 4-Tab Studio UI + Advanced Toggle** | Focused **`Mixer & Apps` \| `Mic` \| `Camera` \| `Setup`** tabs + auto-hiding 3-step checklist + **Advanced Mode** switch tucking EQ/Compressor/Ports away for effortless daily use. |
| **Gaming PC Webcam → OBS Bridge** | Native **`PulseLink Camera Receiver`** OBS source (zero-CPU MJPEG passthrough over `:48280`, LAN auto-discovery, Mirror, Privacy Mute hotkey, hardware **auto-LED-off** when hidden in OBS, Brightness/Exposure/Focus & Lip-Sync offset). |
| **4-Bus Per-App WASAPI Router (Incremental Diff)** | Route any running app (with its **real `.exe` icon**) to **Game (`48200`)**, **Chat (`48201`)**, **Music / VOD (`48204`)**, or **Private (Blocked from OBS)** — incremental worker diff prevents audio glitches when apps open/close. |
| **OBS Audio Return Filter (Zero-Echo)** | Attach **`PulseLink Audio Return`** to any OBS Alert Box / Browser Source (`UDP 48203`) to hear alerts/TTS in your Gaming PC headphones — `0` extra OBS threads, DTX `0%` CPU when quiet, Self-PID excluded so alerts never echo back to OBS. |
| **1-Click Voice Presets + Pure-Rust RNNoise** | Pick **`Natural` / `Broadcast Warm` / `Crisp Vocal`** + toggle **AI Noise Suppression (RNNoise 48 kHz, ~0.3% CPU)** + anti-cheat-safe PTT (`N` / `Mouse4-5`), Input Threshold, and **Mic Test**. |
| **Custom Profiles + User Game Binding & Cues** | Create/rename/delete custom profiles, bind specific game `.exe` files yourself (auto-reverts on exit), get **local-only headphone audio cues** (never leaked to OBS), and control everything from the **System Tray right-click menu**. |
| **Native OBS-Owned Dark Settings Dialog** | Native **`OBS → Tools → PulseLink Settings`** Win32 dark dialog (matches Moonlight OBS Settings, `< 5 ms` open, `< 1 MB` RAM, zero Edge/HTTP, `0%` idle): **1-Click OBS Auto-Setup Sources**, **Moonlight Audio Conflict Warning**, **Global A/V Sync Offset Helper**, **5-Port RTT Diagnostics**, **Test Tone**, and **SHA-256 Self-Updater**. |
| **Asymmetric LAN ↔ Wi-Fi Auto-FEC** | Defaults to `auto` IP discovery (`UDP 48209`) and carries a `HELLO_FLAG_WIFI` capability flag so **XOR-2 FEC** turns ON automatically whenever **either** Gaming PC or Streaming Laptop is on Wi-Fi! |
| **Moonlight Companion & OBS Dock** | Live Sunshine/Moonlight host status + PIN Pair shortcut + pin the exact same **Sarabun TH/EN** Studio UI right inside **OBS Custom Browser Dock** (`:48280`). |
| **SHA-256 Self-Updater** | Both `PulseLinkStudio.exe` and `pulselink-obs.dll` verify `SHA256SUMS.txt` via Windows BCrypt before applying updates. |

---

## ⚡ Performance Benchmarks (v1.0 → v2.0.2 → v2.1.1 Native Ultra-Eco)

Measured live on Windows 11 x64 (`i5-12500H`, `8 GB RAM`, `Wi-Fi 6`) while running **48 kHz 4-Bus PCM + Asymmetric Auto-Wi-Fi FEC + Audio Return** in Sleep-to-Tray mode:

| Metric / ตัวชี้วัด | v1.0 (Pre-Opt) | v2.0.2 (3-Bus Eco) | **v2.1.1 (4-Bus + Audio Return + Native OBS UI)** | Improvement / ผลลัพธ์ |
|---|---|---|---|---|
| **Tray CPU — OBS Standby (Even w/ Custom App Routes)** | `1.66%` total | `0.000%` (apps gated partially) | **`0.0000%` total** (`0` COM scans in Standby) | **True `0.0000%` CPU off-stream** |
| **Tray CPU — OBS Connected (Active 4-Bus Audio)** | `1.66%` total | `0.129%` total | **`0.130%` total** (`0` extra threads for Music Bus) | **12.8× lower CPU** + zero-glitch incremental WASAPI diff |
| **RAM / GPU (Sleep-to-Tray)** | `23.4 MB` / `0% GPU` | `22.1–23.0 MB` / `0.0% GPU` | **`~25.1 MB` / `0.0% GPU`** (Bounded 64-icon cache) | Zero GPU usage while gaming |
| **OBS Settings Dialog RAM (When Open)** | N/A | ~150 MB (`msedge.exe` + HTTP `:48285`) | **`< 1 MB` RAM** (`< 5 ms` open, `0%` idle on close) | **~150× lighter on 8 GB streaming laptops!** |
| **OBS Camera Idle RAM (When Hidden > 5 s)** | Pinned `3.7–8.3 MB` | Pinned `3.7–8.3 MB` | **`0 MB` pinned** (auto-released + Wi-Fi stale-skip) | Zero wasted RAM when camera is off-screen |
| **Streaming PC OBS Heap Churn (Audio + Return + Cam)** | 600 alloc/s | 0 alloc/frame | **0 alloc/frame** (all 4 buses + Return Filter + Cam) | Zero GC/heap stutters on 8 GB laptop |

---

## ⬇️ Download / ดาวน์โหลด

Get the latest builds from **[GitHub Releases](https://github.com/puripong1st/PulseLink/releases/latest)**:

| Asset | Size | Purpose / การใช้งาน |
|---|---|---|
| **`PulseLink-Setup.exe`** | ~2.7 MB | **Recommended Windows Installer** — choose **Gaming PC Mode**, **Streaming PC (OBS) Mode**, or **Both** + automatic Firewall setup (`Private + Public`) |
| **`PulseLink-v2.1.1-Windows-x64.zip`** | ~1.5 MB | Portable bundle (`PulseLinkStudio.exe`, `pulselink-obs.dll`, `.bat` helpers, TH/EN guides) |
| **`PulseLinkStudio.exe`** | ~2.4 MB | Standalone Gaming PC app (4-Bus Router, Audio Return, RNNoise, Webcam Bridge, TH/EN UI) |
| **`pulselink-obs.dll`** | ~1.0 MB | Native OBS Studio 30–33+ 4-Bus Audio, Audio Return Filter, Camera & Native Dark Settings Dialog |
| **`SHA256SUMS.txt`** | <1 KB | Cryptographic checksums verified automatically by both built-in self-updaters |

> **System Requirements / ความต้องการระบบ:**
> - **Gaming PC:** Windows 10 (Build 20348 / 21H2 / 22H2+) or Windows 11 x64 *(for per-app WASAPI Process Loopback)*
> - **Streaming PC:** Windows 10/11 x64 + OBS Studio 30–33+

---

## 🔌 Architecture

```text
[Gaming PC — PulseLinkStudio.exe (Rust v2.1.1 • ~2.4 MB • Sleep-to-Tray: 0% GPU, ~25 MB RAM)]
  ├── 4-Bus Per-App WASAPI Router (Game :48200 / Chat :48201 / Music VOD :48204 / Private • Incremental Diff)
  ├── Pro Mic DSP + Pure-Rust RNNoise + 1-Click Presets + PTT/VAD + Local Cues (:48202)
  ├── Audio Return Player (OBS Alerts/TTS -> Gaming Headphones :48203 • On-Demand WASAPI • Self-PID Zero-Echo)
  ├── Zero-GPU MJPEG Webcam Bridge (Latest-Frame Drop + Wi-Fi Eco 720p30 + Auto-LED-Off :48280/stream/cam)
  └── Embedded 4-Tab Sarabun TH/EN Studio UI (:48280 -> Desktop App & OBS Dock)
                                         ▲  ▼
    48 kHz PCM + DTX + Asymmetric XOR-2 FEC (UDP 48200-48204) & PLKC MJPEG Stream (TCP :48280)
                                         ▲  ▼
[Streaming PC — OBS Studio 30–33+ + pulselink-obs.dll (Native Rust Plugin v2.1.1 • ~1.0 MB)]
  ├── Moonlight Source (by @Paragon-Tweaks — Video Only, D3D11VA Zero-Copy HEVC/AV1)
  ├── PulseLink Audio Receiver — Game (:48200) / Chat (:48201) / Music VOD (:48204) / Mic (:48202)
  ├── PulseLink Audio Return Filter — OBS Alert Box / Browser Source -> Gaming PC Headset (:48203, 0 extra threads)
  ├── PulseLink Camera Receiver — Gaming PC Webcam (:48280, Auto-Discover IP, Stale-Skip + Idle RAM Free)
  └── OBS Tools → PulseLink Settings (Native OBS-Owned Dark Win32 Dialog, <1 MB RAM, 1-Click Auto-Setup & Sync)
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
