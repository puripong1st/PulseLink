# PulseLink Studio — Product Brief (`PRODUCT.md`)

- **Product:** PulseLink v2.0 (`PulseLink Studio` + `PulseLink OBS Audio & Camera Plugin`)
- **Surface Mode:** `Operate` (precision broadcast audio/camera console & dual-PC streaming companion)
- **Users:** Dual-PC streamers (e.g., Gaming PC `i7-6700 / RTX 3060` + Streaming Laptop `i5-12500H / 8GB RAM`) pairing Moonlight OBS (Video Only) with PulseLink (3-Bus Per-App Audio + Pro Mic + Gaming PC Webcam).
- **Languages:** Bilingual Thai (`TH`) & English (`EN`), switchable live via header pill and persisted to `PulseLink.json`.
- **Core Jobs-to-be-Done:**
  1. Simple 4-tab layout (`Mixer & Apps | Mic | Camera | Setup`) with an **Advanced Mode** toggle hiding EQ, Compressor, Auto-Ducking, Camera Pro controls, Lip-Sync, and manual UDP ports during everyday use.
  2. Route any running Windows app to **Game Bus**, **Chat Bus**, or **Private (Blocked)** in one click with real `.exe` icons and logarithmic `% / dB` vertical faders + exact numeric entry.
  3. Control Gaming PC Microphone via **Push-to-Talk** (default `N`, mouse side buttons supported, anti-cheat safe), **Push-to-Mute**, or **Open Mic (Always Open / Visual Input Threshold)** + **1-Click Voice Presets** + **Pure-Rust AI Noise Suppression (RNNoise)** + **Mic Test**.
  4. Stream Gaming PC USB Webcam directly into OBS via native **`PulseLink Camera Receiver`** (zero-CPU MJPEG passthrough over `:48280`, auto-discovery, Mirror, Privacy Mute hotkey, hardware auto-LED-off when hidden in OBS, Brightness/Exposure/Focus & Lip-Sync offset).
  5. Stay hands-free while gaming with **Custom Profiles + User-Defined Game Auto-Switch**, **Local-Only Headphone Audio Cues** (excluded from OBS Game Bus), dynamic **System Tray Quick Menu**, and Sleep-to-Tray (**0.0% GPU, ~14 MB RAM, < 0.4% CPU**).
