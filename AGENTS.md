---
description: PulseLink project rules — ultra-low resource engineering, mandatory verification, local deployment, and full GitHub/Release update workflow.
---

# PulseLink Engineering & Release Rules (`AGENTS.md`)

These rules apply automatically to every task in the **PulseLink** repository (`puripong1st/PulseLink`).

---

## 1. Core Product Identity & UX Standards

- **Language:** Match the user's language (Thai `ภาษาไทย` in → Thai out). Keep all user-facing UIs (`ui/index.html`, `ui/i18n/th.json`, `ui/i18n/en.json`, `crates/pulselink-obs/src/tools_ui.html`) and guides bilingual **TH / EN**.
- **Visual Design (`DESIGN.md`):** Obsidian Dark theme (`#070B12` / `#0D1420` / `#38BDF8` / `#22C55E`), Sarabun font, crisp inline Lucide-style SVGs. **Never use emoji in UI controls.**
- **Zero Bloat / Simplicity First:** Keep the 4-tab layout (`Mixer & Apps` | `Mic` | `Camera` | `Setup`) clean for daily streamers; tuck technical/power-user controls behind **Advanced Mode**.
- **No Unsolicited Pre-Seeded Rules:** Never pre-populate default profiles or app routers with hardcoded apps (such as `discord.exe` or `spotify.exe`) that the user did not explicitly add.
- **Moonlight OBS Positioning & SEO:** Preserve PulseLink's positioning as a zero-virtual-cable, zero-VoiceMeeter, ultra-lightweight (`~2.4 MB`) alternative to SonoBus / ShadowBridge / VoiceMeeter+VBAN, and companion to **[Paragon-Tweaks/moonlight-obs](https://github.com/Paragon-Tweaks/moonlight-obs)** (`@Paragon-Tweaks`).

---

## 2. Mandatory Ultra-Low Resource & Performance Doctrine (Both PCs)

Every change MUST protect or improve CPU, RAM, GPU, and latency on **both** machines:

### Gaming PC (`crates/pulselink-studio`)
- **Resource Targets (Sleep-to-Tray):**
  - GPU: **`0.0%`**
  - RAM: **`~22–23 MB`**
  - CPU (OBS Auto-Standby / Off-Stream): **`0.000%` total**
  - CPU (Active Audio Stream): **`< 0.15%` total** (`10 ms` native WASAPI frame + DTX silence skip + Kernel high-resolution waitable timer + event-driven WASAPI mic capture)
- **Zero Background Process Spawns:** Never spawn external processes (`tasklist.exe`, `cmd.exe`, `powershell.exe`, `netsh`) inside background polling loops — use native Win32 APIs in-memory (`GetBestInterface` / `GetIfEntry`, ToolHelp32, COM).
- **Networking & UI Efficiency:**
  - Keep **HTTP/1.1 `keep-alive`** for local Studio API (`server.rs`) and pause UI polling when `document.hidden` is true.
  - Detect client disconnects explicitly on streaming endpoints (`/stream/cam`, `/api/cam/preview`) so webcam capture stops immediately when viewers leave.
- **Anti-Cheat Safety:** Never inject into game processes or install virtual audio drivers; use only documented Windows WASAPI Process Loopback and `GetAsyncKeyState` polling for PTT.

### Streaming PC (`crates/pulselink-obs`)
- **Zero Per-Frame Heap Allocations in Hot Paths:**
  - Audio receiver (`run_receiver_thread`): reuse `pcm_scratch` via `JitterFecReceiver::pop_frame_into`; keep telemetry strictly lock-free (`Atomic*` with `Ordering::Relaxed`).
  - Camera receiver (`run_camera_receiver_thread`): reuse `jpeg_buf` and `rgba_buf` via `zune_jpeg::JpegDecoder::decode_into` + SIMD-friendly `[u8; 4]::reverse()` horizontal mirror.
- **Zero Idle Overhead for OBS Tools Panel (`Tools → PulseLink Settings`):**
  - Never start an HTTP server thread or make outbound GitHub network calls on `obs_module_load()`.
  - Start the on-demand local server (`127.0.0.1:48285`) strictly when clicked, and auto-shut down immediately on window close (`POST /api/close` ~1.2 s grace + idle timeout).
- **ABI Stability Across OBS 30–33+:** Resolve `obs.dll` and `obs-frontend-api.dll` dynamically via `GetModuleHandleA` + `GetProcAddress` (pure C ABI — zero Qt C++ linkage).
- **Camera Auto-LED-Off:** Hook `show` / `hide` (not `activate` / `deactivate`) so OBS Studio Mode preview stays live and hiding the camera drops TCP so the Gaming PC webcam LED turns OFF immediately.
- **Non-Intrusive Diagnostics:** UDP RTT probes from OBS Tools MUST use `bus_id = 0xFE` so `pulselink-studio` replies `PLKP` without hijacking live OBS audio peers or waking OBS Auto-Standby.

---

## 3. Mandatory Verification Before Claiming Completion

Never claim a feature or optimization works without running real checks:

1. **Unit Tests (0 warnings):** `cargo test --workspace` — all tests must pass cleanly.
2. **Release Build (0 warnings):** `cargo build --release --workspace`.
3. **Frontend & i18n Integrity (when UI changes):**
   - Validate embedded JS with `node --check`.
   - Verify 100% key parity between `ui/i18n/th.json` and `ui/i18n/en.json`.
4. **OBS Plugin ABI Check:** Load `target\release\pulselink_obs.dll` and verify all 6 exports (`obs_module_set_pointer`, `obs_module_ver`, `obs_module_name`, `obs_module_description`, `obs_module_load`, `obs_module_unload`).
5. **Live E2E & Resource Verification:** Test live endpoints (`/api/state`, UDP `PLKH → PLKP`, Tools panel endpoints) and measure real CPU/RAM when engine/network code changes. Report honest caveats if physical hardware (e.g., webcam) is not attached.

---

## 4. Mandatory Post-Update Release & Local Deployment Checklist

Whenever an update is completed and ready to ship, execute **all 5 steps** in order without skipping:

### Step 1 — Synchronize Semantic Version (`vX.Y.Z`) Everywhere
Always increment the version cleanly when code changes (never silently overwrite an older release version):
- `crates/pulselink-proto/Cargo.toml`
- `crates/pulselink-dsp/Cargo.toml`
- `crates/pulselink-studio/Cargo.toml`
- `crates/pulselink-obs/Cargo.toml`
- `crates/pulselink-obs/src/lib.rs` (`obs_module_name` and `obs_module_load` log string)
- `installer/PulseLink.iss` (`#define MyAppVersion "X.Y.Z"`)
- `.github/workflows/release.yml` (default release tag)
- `README.md` (download zip filename, version labels, and updated **before/after performance benchmarks** whenever performance changed)

### Step 2 — Rebuild All Distribution & Release Assets
- Copy `target\release\PulseLinkStudio.exe` → `dist\PulseLinkStudio.exe` and `target\release\pulselink_obs.dll` → `dist\pulselink-obs.dll`.
- Build portable zip: `release-assets\PulseLink-vX.Y.Z-Windows-x64.zip` (containing `PulseLinkStudio.exe`, `pulselink-obs.dll`, `Install-OBS-Plugin.bat`, `Allow-Firewall-OBS-PC.bat`, `Allow-Firewall-Gaming-PC.bat`, `README.md`, `LICENSE`, `docs\GUIDE-TH.md`, `docs\GUIDE-EN.md`).
- Build Inno Setup installer using `C:\Users\aunkh\AppData\Local\Programs\Inno Setup 6\ISCC.exe installer\PulseLink.iss` → copy to `release-assets\PulseLink-Setup.exe`.
- Copy `dist\PulseLinkStudio.exe` and `dist\pulselink-obs.dll` into `release-assets\`.
- Generate lowercase `release-assets\SHA256SUMS.txt` for all 4 binary/archive files (`PulseLink-Setup.exe`, `PulseLink-vX.Y.Z-Windows-x64.zip`, `PulseLinkStudio.exe`, `pulselink-obs.dll`).

### Step 3 — Update Local Machine Installation
- Update `dist\PulseLinkStudio.exe` (and `C:\Program Files\PulseLink\PulseLinkStudio.exe` if present).
- Update OBS plugin at `C:\ProgramData\obs-studio\plugins\pulselink-obs\bin\64bit\pulselink-obs.dll` and verify its SHA-256 equals `release-assets\pulselink-obs.dll`.
  - If `obs64.exe` is currently running and locks the DLL, do not force-kill OBS without user consent unless the user explicitly asked to update/restart OBS.

### Step 4 — Git Commit, Tag & Push
- Verify `git status` contains no ignored build artifacts (`target/`, `dist/`, `release-assets/`, `PulseLink.json`, `.agents/`).
- Commit with a clear conventional message, create annotated tag `vX.Y.Z`, and push both:
  - `git push origin main`
  - `git push origin vX.Y.Z`

### Step 5 — Publish Latest GitHub Release & Verify via GitHub API
- Publish GitHub Release `vX.Y.Z` marked as **Latest** on `https://github.com/puripong1st/PulseLink/releases` with:
  - Clear changelog + before/after benchmarks (when applicable) + SHA-256 checksums.
  - All **5** assets attached: `PulseLink-Setup.exe`, `PulseLink-vX.Y.Z-Windows-x64.zip`, `PulseLinkStudio.exe`, `pulselink-obs.dll`, `SHA256SUMS.txt`.
- Keep GitHub Repository **About Description** and **20 SEO Topics** aligned with current features.
- Verify live via `https://api.github.com/repos/puripong1st/PulseLink/releases/latest` that `tag_name == vX.Y.Z` and all 5 assets are present and non-empty.
