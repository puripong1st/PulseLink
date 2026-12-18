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

**English:** **PulseLink v2.0** is an ultra-low-latency Dual-PC broadcast **audio + webcam** suite and Moonlight OBS companion built in **100% pure Rust**. Route individual Windows apps into **3 independent OBS buses** (`Game`, `Chat`, `Private/Blocked`), process your Gaming PC mic with **1-click Voice Presets + pure-Rust AI Noise Suppression (RNNoise)**, bridge your **Gaming PC Webcam** directly into OBS with **0% GPU / near-0% CPU MJPEG passthrough** (auto-LED-off when hidden in OBS), and sleep cleanly to the System Tray (**0.0% GPU, ~14 MB RAM, < 0.4% CPU**) while gaming — with **zero virtual audio cables**.

**ภาษาไทย:** **PulseLink v2.0** คือชุดระบบส่ง-รับ**เสียง + กล้องเว็บแคม**สำหรับสตรีม **Dual-PC** และคู่หู **Moonlight OBS** ที่เขียนด้วยภาษา **Rust แท้ 100%** แยกเสียงรายโปรแกรมเข้า OBS ได้สูงสุด **3 แทร็กอิสระ** (`Game`, `Chat`, `Private/ปิดไม่ให้เข้าสตรีม`), ปรับเสียงไมค์ง่ายด้วย **พรีเซต 1 คลิก + AI ตัดเสียงรบกวน (RNNoise)**, เชื่อม **กล้องเว็บแคมจากเครื่องเล่นเกมเข้า OBS** แบบ MJPEG แทบไม่กิน CPU (ไฟกล้องดับเองเมื่อปิดใน OBS), มีเสียงติ๊ดเตือนในหูฟังที่ไม่หลุดเข้าสตรีม และหน้าจอ **4 แท็บเรียบง่าย** พร้อมสวิตช์โหมดขั้นสูง พับลง System Tray ตอนเล่นเกมกิน **GPU 0.0% / RAM ~14 MB / CPU < 0.4%** โดย**ไม่ต้องลง Virtual Audio Cable**

---

## ✨ Key Features / ฟีเจอร์เด่น

| Feature / ฟีเจอร์ | Details / รายละเอียด |
|---|---|
| **Clean 4-Tab Studio UI + Advanced Toggle** | Focused **`Mixer & Apps` \| `Mic` \| `Camera` \| `Setup`** tabs + auto-hiding 3-step checklist + **Advanced Mode** switch tucking EQ/Compressor/Ports away for effortless daily use. |
| **Gaming PC Webcam → OBS Bridge** | Native **`PulseLink Camera Receiver`** OBS source (zero-CPU MJPEG passthrough over `:48280`, LAN auto-discovery, Mirror, Privacy Mute hotkey, hardware **auto-LED-off** when hidden in OBS, Brightness/Exposure/Focus & Lip-Sync offset). |
| **3-Bus Per-App WASAPI Router** | Route any running app (with its **real `.exe` icon**) to **Game (`48200`)**, **Chat (`48201`)**, or **Private (Blocked from OBS)** — still audible in Gaming PC headphones. |
| **1-Click Voice Presets + Pure-Rust RNNoise** | Pick **`Natural` / `Broadcast Warm` / `Crisp Vocal`** + toggle **AI Noise Suppression (RNNoise 48 kHz, ~0.3% CPU)** + anti-cheat-safe PTT (`N` / `Mouse4-5`), Input Threshold, and **Mic Test**. |
| **Custom Profiles + User Game Binding & Cues** | Create/rename/delete custom profiles, bind specific game `.exe` files yourself (auto-reverts on exit), get **local-only headphone audio cues** (never leaked to OBS), and control everything from the **System Tray right-click menu**. |
| **LAN Auto-Discovery + Firewall Punch** | Defaults to `auto` IP discovery (`UDP 48209`) and uses outbound `PLKH` heartbeats + **XOR-2 FEC** to punch through Windows Public Wi-Fi Firewalls cleanly. |
| **Moonlight Companion & OBS Dock** | Live Sunshine/Moonlight host status + PIN Pair shortcut + pin the exact same **Sarabun TH/EN** Studio UI right inside **OBS Custom Browser Dock** (`:48280`). |
| **SHA-256 Self-Updater** | Checks GitHub Releases automatically, verifies `SHA256SUMS.txt`, and launches the upgrade in one click. |

---

## ⚡ Performance Benchmarks (v1.0 → v2.0.0 → v2.0.1 Ultra-Eco) / ผลวัดประสิทธิภาพก่อน–หลังอัปเดต

Measured live on Windows x64 while running **48 kHz PCM + Auto-Wi-Fi FEC** in Sleep-to-Tray mode:

| Metric / ตัวชี้วัด | v1.0 (Pre-Opt) | v2.0.0 (5 ms Opt) | v2.0.1 (Ultra-Eco 10 ms + DTX) | Improvement / ผลลัพธ์ |
|---|---|---|---|---|
| **Tray CPU — OBS Standby (Off-Stream)** | `26.56%` of 1 core (`1.66%` total) | `4.99%` of 1 core (`0.31%` total) | **`0.00%`** of 1 core (**`0.000%` total**) | **0.000% CPU while off-stream** (wakes <10 ms on OBS open) |
| **Tray CPU — OBS Connected (Active Audio)** | `26.56%` of 1 core (`1.66%` total) | `4.99%` of 1 core (`0.31%` total) | **`2.06%`** of 1 core (**`0.129%` total**) | **12.9× lower CPU** (10 ms native WASAPI + DTX + Kernel Timer) |
| **RAM / GPU (Sleep-to-Tray)** | `23.4 MB` / `0% GPU` | `22.9 MB` / `0.0% GPU` | **`22.1–23.0 MB` / `0.0% GPU`** | Zero GPU usage while gaming |
| **HTTP Thread Spawns & `TIME_WAIT` Sockets** | ~375 threads/min (`Connection: close`) | 1 persistent socket | **1 persistent socket** (HTTP/1.1 `keep-alive` 24/24) | **~100× fewer thread/socket churn** |
| **Background Process Spawns (`tasklist.exe`)** | Spawns every 5 s | 0 spawns | **0 spawns** (in-memory + Win32 IP Helper) | Zero Defender/EDR micro-stutters |
| **Streaming PC OBS Heap Churn (Audio + Cam)** | 600 alloc/s + `220–500 MB/s` (Cam) | 0 alloc/frame | **0 alloc/frame** (`pop_frame_into` + `decode_into` + SIMD) | Zero per-frame heap churn on 8 GB laptop |

---

## ⬇️ Download / ดาวน์โหลด

Get the latest builds from **[GitHub Releases](https://github.com/puripong1st/PulseLink/releases/latest)**:

| Asset | Purpose / การใช้งาน |
|---|---|
| **`PulseLink-Setup.exe`** | **Recommended Windows Installer** — choose **Gaming PC Mode**, **Streaming PC (OBS) Mode**, or **Both** + automatic Firewall setup (`Private + Public`) |
| **`PulseLink-v2.0.1-Windows-x64.zip`** | Portable bundle (`PulseLinkStudio.exe`, `pulselink-obs.dll`, `.bat` helpers, TH/EN guides) |
| **`PulseLinkStudio.exe`** | Standalone Gaming PC app (embedded Sarabun offline fonts, 4-tab TH/EN UI, RNNoise, Webcam Bridge) |
| **`pulselink-obs.dll`** | Native OBS Studio 30 / 31 / 32 / 33+ audio & camera receiver plugin |
| **`SHA256SUMS.txt`** | Cryptographic checksums verified automatically by the built-in self-updater |

> **System Requirements / ความต้องการระบบ:**
> - **Gaming PC:** Windows 10 (Build 20348 / 21H2 / 22H2+) or Windows 11 x64 *(for per-app WASAPI Process Loopback)*
> - **Streaming PC:** Windows 10/11 x64 + OBS Studio 30–33+

---

## 🔌 Architecture

```text
[Gaming PC — PulseLinkStudio.exe (Rust v2.0 • Sleep-to-Tray: 0% GPU, ~14 MB RAM)]
  ├── Per-App WASAPI Router (Game :48200 / Chat :48201 / Private • Self-PID Excluded)
  ├── Pro Mic DSP + Pure-Rust RNNoise + 1-Click Presets + PTT/VAD + Local Cues (:48202)
  ├── Zero-CPU Media Foundation MJPEG Webcam Bridge + Auto-LED-Off (:48280/stream/cam)
  ├── LAN Auto-Discovery Beacon (:48209), User Game Auto-Profiles & Moonlight Companion
  └── Embedded 4-Tab Sarabun TH/EN Studio UI (:48280 -> Desktop App & OBS Dock)
                                         │
          48 kHz 5 ms PCM + XOR-2 FEC (UDP)  &  PLKC MJPEG Stream (TCP :48280)
                                         ▼
[Streaming PC — OBS Studio 30–33+ + pulselink-obs.dll (Native Rust Plugin v2.0)]
  ├── Moonlight Source (Video Only — D3D11VA Zero-Copy HEVC)
  ├── PulseLink Audio Receiver — Game Bus  (UDP 48200)
  ├── PulseLink Audio Receiver — Chat Bus  (UDP 48201)
  ├── PulseLink Audio Receiver — Mic Bus   (UDP 48202)
  └── PulseLink Camera Receiver — Gaming PC Webcam (TCP :48280, Auto-Discover IP)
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
