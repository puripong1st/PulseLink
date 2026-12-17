<div align="center">

<img src="assets/banner.svg" alt="PulseLink — Dual-PC Pro Broadcast Audio Suite & Moonlight Companion" width="100%"/>

<br/>

[![Release](https://img.shields.io/github/v/release/puripong1st/PulseLink?style=for-the-badge&color=22c55e&label=Download)](https://github.com/puripong1st/PulseLink/releases/latest)
[![Rust](https://img.shields.io/badge/Built%20with-Rust-f97316?style=for-the-badge&logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Windows-10%2F11%20x64-0284c7?style=for-the-badge&logo=windows)](https://github.com/puripong1st/PulseLink/releases/latest)
[![OBS Studio](https://img.shields.io/badge/OBS%20Studio-30%20--%2033%2B-302E31?style=for-the-badge&logo=obsstudio)](https://obsproject.com/)
[![License: MIT](https://img.shields.io/badge/License-MIT-38bdf8?style=for-the-badge)](LICENSE)

<h3>
  <a href="https://github.com/puripong1st/PulseLink/releases/latest">⬇️ Download Latest Release</a>
  &nbsp;•&nbsp;
  <a href="docs/GUIDE-TH.md">🇹🇭 คู่มือภาษาไทย (คู่กับ Moonlight OBS)</a>
  &nbsp;•&nbsp;
  <a href="docs/GUIDE-EN.md">🇬🇧 English Setup Guide (with Moonlight OBS)</a>
</h3>

</div>

---

## ⚡ What is PulseLink? / PulseLink คืออะไร?

**English:** **PulseLink** is an ultra-low-latency Dual-PC broadcast audio suite and Moonlight OBS companion built in **100% pure Rust**. Route individual Windows apps into **3 independent OBS buses** (`Game`, `Chat`, `Private/Blocked`), process your Gaming PC microphone with **0-ms Rust DSP** (Push-to-Talk, Input Threshold, 80 Hz HPF, 3-Band EQ, Compressor, Limiter, Mic Test), and sleep cleanly to the System Tray (**0.0% GPU, ~14 MB RAM, < 0.4% CPU**) while gaming — with **zero virtual audio cables**.

**ภาษาไทย:** **PulseLink** คือชุดระบบส่ง-รับเสียงสำหรับสตรีม **Dual-PC** และคู่หู **Moonlight OBS** ที่เขียนด้วยภาษา **Rust แท้ 100%** แยกเสียงรายโปรแกรมเข้า OBS ได้สูงสุด **3 แทร็กอิสระ** (`Game`, `Chat`, `Private/ปิดไม่ให้เข้าสตรีม`) พร้อมระบบ **Mic DSP ไร้ดีเลย์** (ปุ่มพูด Push-to-Talk เริ่มต้น `N` + เมาส์ข้าง `Mouse4/5`, ไมค์ปกติแบบรับทั้งหมดหรือกำหนด Input Threshold, ทดลองฟังเสียงไมค์, 80 Hz HPF, 3-Band EQ, Compressor, Limiter และ Auto-Ducking เปิด/ปิดอิสระ) พับลง System Tray ตอนเล่นเกมกิน **GPU 0.0% / RAM ~14 MB / CPU < 0.4%** โดย**ไม่ต้องลง Virtual Audio Cable**

---

## ✨ Key Features / ฟีเจอร์เด่น

| Feature / ฟีเจอร์ | Details / รายละเอียด |
|---|---|
| **3-Bus Per-App WASAPI Router** | Route any running app (with its **real `.exe` icon**) to **Game (`48200`)**, **Chat (`48201`)**, or **Private (Blocked from OBS)** — still audible in Gaming PC headphones. |
| **Precision Logarithmic Faders** | Switch **`%` ↔ `dB`** live, hold **`Shift`** or scroll for **`0.1`** fine stepping, **type exact numbers directly**, double-click to reset (`100%` / `0.0 dB`). |
| **Pro Mic Modes (Anti-Cheat Safe)** | **Push-to-Talk** (default **`N`**, binds any key or **`Mouse4`/`Mouse5`** via hook-free `GetAsyncKeyState`), **Push-to-Mute**, **Always Open**, and **Voice Activity Input Threshold** with an interactive live `-60..0 dB` bar. |
| **0-ms Rust Mic DSP + Mic Test** | **80 Hz High-Pass Filter**, **3-Band EQ** (`120 Hz / 1.2 kHz / 6.5 kHz`), **Soft-Knee Compressor** (live GR meter), **Peak Limiter**, and 1-click **Mic Test** local headphone monitor. |
| **Optional Auto-Ducking** | Toggle **ON / OFF** freely (default **OFF**). Smoothly ducks `Game` (or `Game + Chat`) while speaking. |
| **Quick Profiles & Sleep-to-Tray** | 1-click presets (`Competitive FPS`, `Just Chatting`, `Chill & Music`). Closing the window frees 100% of WebView GPU/RAM while staying active in the System Tray. |
| **LAN Auto-Discovery + Firewall Punch** | Finds your OBS PC automatically (`UDP 48209`) and uses outbound `PLKH` heartbeats + **XOR-2 FEC** to punch through Windows Public Wi-Fi Firewalls cleanly. |
| **Moonlight Companion & OBS Dock** | Live Sunshine/Moonlight host status + PIN Pair shortcut + pin the exact same **Sarabun TH/EN** Studio UI right inside **OBS Custom Browser Dock** (`:48280`). |
| **SHA-256 Self-Updater** | Checks GitHub Releases automatically, verifies `SHA256SUMS.txt`, and launches the upgrade in one click. |

---

## ⬇️ Download / ดาวน์โหลด

Get the latest builds from **[GitHub Releases](https://github.com/puripong1st/PulseLink/releases/latest)**:

| Asset | Purpose / การใช้งาน |
|---|---|
| **`PulseLink-Setup.exe`** | **Recommended Windows Installer** — choose **Gaming PC Mode**, **Streaming PC (OBS) Mode**, or **Both** + automatic Firewall setup (`Private + Public`) |
| **`PulseLink-v1.0.0-Windows-x64.zip`** | Portable bundle (`PulseLinkStudio.exe`, `pulselink-obs.dll`, `.bat` helpers, TH/EN guides) |
| **`PulseLinkStudio.exe`** | Standalone Gaming PC app (embedded Sarabun offline fonts, TH/EN UI, app icon) |
| **`pulselink-obs.dll`** | Native OBS Studio 30 / 31 / 32 / 33+ audio receiver plugin |
| **`SHA256SUMS.txt`** | Cryptographic checksums verified automatically by the built-in self-updater |

> **System Requirements / ความต้องการระบบ:**
> - **Gaming PC:** Windows 10 (Build 20348 / 21H2 / 22H2+) or Windows 11 x64 *(for per-app WASAPI Process Loopback)*
> - **Streaming PC:** Windows 10/11 x64 + OBS Studio 30–33+

---

## 🔌 Architecture

```text
[Gaming PC — PulseLinkStudio.exe (Rust • Sleep-to-Tray: 0% GPU, ~14 MB RAM)]
  ├── Per-App WASAPI Router (Game Bus :48200 / Chat Bus :48201 / Private Blocked)
  ├── 0-ms Rust Mic DSP + PTT (N / Mouse4-5) + VAD Threshold + Mic Test (:48202)
  ├── LAN Auto-Discovery Beacon (:48209) & Moonlight/Sunshine Companion
  └── Embedded Sarabun TH/EN Pro Studio UI (:48280 -> Desktop App & OBS Dock)
                                         │
                  48 kHz 5 ms Raw PCM + XOR-2 FEC + PLKH Handshake
                                         ▼
[Streaming PC — OBS Studio 30–33+ + pulselink-obs.dll (Native Rust Plugin)]
  ├── Moonlight Source (Video Only — D3D11VA Zero-Copy HEVC)
  ├── PulseLink Audio Receiver — Game Bus  (UDP 48200)
  ├── PulseLink Audio Receiver — Chat Bus  (UDP 48201)
  └── PulseLink Audio Receiver — Mic Bus   (UDP 48202)
```

---

## 🚀 Quick Start / เริ่มใช้งานด่วน

1. **Detailed Thai Guide:** 👉 [docs/GUIDE-TH.md](docs/GUIDE-TH.md)
2. **Detailed English Guide:** 👉 [docs/GUIDE-EN.md](docs/GUIDE-EN.md)

**TL;DR (3 Steps):**
1. Run **`PulseLink-Setup.exe`** on Gaming PC (`Gaming PC Mode`) and on Streaming PC (`Streaming PC Mode`).
2. In OBS: set **Moonlight Source → Audio Channels = `Disabled (Video Only)`**, then add **`PulseLink Audio Receiver`** sources (`Game Bus`, optional `Chat Bus`, and `Gaming PC Mic`) with Gaming PC IP = `auto` (or explicit IP).
3. In OBS: open **Docks → Custom Browser Docks…** and add `http://<Gaming-PC-IP>:48280` to control per-app muting, faders, mic threshold, and profiles live while streaming!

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

Released under the [MIT License](LICENSE) — crafted by [@puripong1st](https://github.com/puripong1st).
