# PulseLink Studio — Product Brief (`PRODUCT.md`)

- **Product:** PulseLink (`PulseLink Studio` + `PulseLink OBS Plugin`)
- **Surface Mode:** `Operate` (precision broadcast audio mixer & dual-PC streaming console)
- **Users:** Dual-PC streamers (e.g., Gaming PC `i7-6700 / RTX 3060` + Streaming Laptop `i5-12500H / 8GB RAM`) pairing Moonlight OBS (Video Only) with PulseLink (3-Bus Per-App Audio + Mic).
- **Languages:** Bilingual Thai (`TH`) & English (`EN`), switchable live via header pill and persisted to `PulseLink.json`.
- **Core Jobs-to-be-Done:**
  1. Route any running Windows app to **Game Bus**, **Chat Bus**, or **Private (Blocked)** in one click with real `.exe` icons and logarithmic `% / dB` vertical faders + exact numeric entry.
  2. Control Gaming PC Microphone via **Push-to-Talk** (default `N`, mouse side buttons supported, anti-cheat safe), **Push-to-Mute**, or **Open Mic (Always Open / Visual Input Threshold)** + 0-ms Rust DSP (80 Hz HPF, 3-Band EQ, Compressor, Limiter) + **Mic Test** local headphone monitor.
  3. Toggle **Auto-Ducking** freely (default OFF), switch **Quick Profiles**, monitor **Moonlight/Sunshine** status, auto-discover OBS over LAN with RTT ping, and self-update from GitHub Releases.
  4. Sleep-to-Tray while gaming (**0.0% GPU, ~12–16 MB RAM, < 0.4% CPU**), while sharing the exact same responsive UI inside an **OBS Custom Browser Dock**.
