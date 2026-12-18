# PulseLink + Moonlight OBS vs OBS DistroAV (NDI 6) — เจาะลึกทุกแง่มุม (TH / EN)

> **เอกสารเปรียบเทียบเชิงเทคนิคแบบตรงไปตรงมา (No-BS Engineering Comparison)**
> เปรียบเทียบชุดสตรีม Dual-PC ไร้แคปเจอร์การ์ดระหว่าง **[PulseLink v2.1.0](https://github.com/puripong1st/PulseLink) + [Moonlight OBS](https://github.com/Paragon-Tweaks/moonlight-obs)** กับ **[OBS DistroAV (NDI 6)](https://obsproject.com/forum/resources/distroav-network-audio-video-in-obs-studio-using-ndi%C2%AE-technology.528/)** ครบทุกมิติ: **CPU, GPU, RAM, Wi-Fi 6 vs LAN, ความหน่วง, การแยกเสียง 4 แทร็ก + VOD, Audio Return, กล้องเว็บแคม, ความง่ายในการใช้งาน และข้อดี-ข้อเสียจริงของทั้งสองฝั่ง**

---

## 1. ตารางเปรียบเทียบแบบหมัดต่อหมัด (Head-to-Head Matrix)

| มิติการเปรียบเทียบ / Dimension | **PulseLink v2.1.0 + Moonlight OBS** | **DistroAV (NDI 6) — โหมด OBS-to-OBS** | **DistroAV (NDI 6) — โหมด NDI Screen Capture HX** |
|---|---|---|---|
| **CPU เครื่องเล่นเกม (Gaming PC)** | **~1.5–2.5% รวม**<br>Sunshine ใช้ชิป NVENC + PulseLink กิน **`0.13%`** (`0.000%` ตอนปิด OBS) | **~15–30% CPU (หนักมาก!)**<br>OBS Scene + เข้ารหัส SpeedHQ บน CPU ทำให้ 1% Low FPS ร่วง | **~2–4% CPU**<br>ใช้ NVENC บนการ์ดจอ NVIDIA |
| **GPU เครื่องเล่นเกม (Gaming PC)** | **~1–3%** (Desktop Duplication + NVENC, PulseLink **`0.0%` GPU**) | **~8–15%** (OBS Compositor แย่ง CUDA กับเกม) | **~2–4%** |
| **RAM เครื่องสตรีม (Streaming PC / 8 GB Laptop)** | **เบาสุด (~150–250 MB เพิ่มบน OBS)**<br>Moonlight Zero-Copy D3D11VA + PulseLink `0 alloc/frame` + Native Settings **`< 1 MB` RAM** | **หนักมาก (~400–650 MB+ เพิ่มบน OBS)**<br>NDI 6 Runtime + บัฟเฟอร์ Uncompressed เสี่ยงล้นลง Pagefile | **ปานกลาง (~300–450 MB เพิ่มบน OBS)**<br>NDI 6 Runtime + ตัวถอดรหัส HX |
| **แบนด์วิดท์บน Wi-Fi 6 (Link 400 Mbps)** | **~38–58 Mbps รวมภาพ+เสียง+กล้อง**<br>ใช้เพียง ~25% ของความเร็ว Wi-Fi จริง ลื่นและเสถียร | **ใช้งานจริงไม่ได้ (130–150 Mbps เฉพาะภาพ 1080p60)**<br>เกินความจุ Wi-Fi 6 จริง ภาพกระตุก/เสียงหลุด/ดีเลย์ไหล | **~20–60 Mbps**<br>พอใช้งานบน Wi-Fi ได้ แต่ไวต่อ Jitter และบั๊ก RUDP บน Win11 |
| **ความหน่วง (End-to-End Latency)** | **~3–12 ms (ต่ำสุด)**<br>Moonlight ~3–5 ms + PulseLink ~5–10 ms | **~20–50 ms**<br>(และไหลเพิ่มขึ้นเรื่อยๆ หากเครือข่ายสะดุด) | **~30–70 ms**<br>มีบัฟเฟอร์ถอดรหัส HX หลายเฟรม |
| **แยกเสียงรายโปรแกรม (`Game` / `Chat` / `Music VOD` / `Private`)** | **มีในตัว 100% (Native WASAPI Process Loopback)**<br>ไม่ต้องลง VoiceMeeter / VB-Cable + ปิด Music จาก VOD Track 2 ใน 1 คลิก | ต้องเปิด OBS หนักๆ บนเครื่องเกม + จัด `Application Audio Capture (BETA)` เอง | **ทำไม่ได้!** ส่งได้แค่เสียงรวมเครื่อง 1 ช่อง + ไมค์ 1 ช่อง (ต้องพึ่ง VoiceMeeter/Virtual Cable) |
| **ส่งเสียงแจ้งเตือน/โดเนทจาก OBS กลับเข้าหูฟังเครื่องเกม (Audio Return)** | **มีในตัว (OBS Filter `UDP 48203`)**<br>`0` เธรดเพิ่ม, DTX `0%` CPU ตอนเงียบ, Self-PID ไม่สะท้อนกลับเข้าสตรีม | **ทำได้** (ผ่าน Dedicated NDI Audio Output + NDI Studio Monitor) | **ทำได้** (ต้องลง NDI Studio Monitor / Audio Direct เพิ่ม) |
| **AI ตัดเสียงไมค์ (RNNoise) + Voice Presets + PTT** | **มีในตัวบนเครื่องเกม** (Pure-Rust RNNoise 48 kHz ~0.3% CPU, Hook-free Anti-Cheat safe) | ไม่มีใน NDI (ต้องไปใส่ Filter เพิ่มเองใน OBS) | ไม่มี |
| **การป้องกัน Packet Loss บน Wi-Fi** | **Asymmetric XOR-2 FEC + DTX**<br>เปิด FEC อัตโนมัติแม้เครื่องเกมต่อ LAN แต่โน๊ตบุ๊คต่อ Wi-Fi | ไม่มี FEC (RUDP/TCP สะดุดแล้วเสียงแตกหรือค้าง) | พึ่ง TCP/RUDP (แพ็กเก็ตหายแล้วภาพค้างรอ Retransmit) |
| **กล้องเว็บแคมจากเครื่องเกม → OBS** | **มีในตัว (`0%` GPU)**<br>Latest-Frame Drop กันภาพค้างบน Wi-Fi + ไฟกล้องดับเอง + คืน RAM อัตโนมัติตอนซ่อน | ทำได้ (แต่กิน CPU/Wi-Fi หนักมากถ้าส่ง High-Bandwidth เพิ่ม) | ต้องรัน NDI Webcam / NDI Tools แยกอีกตัว |
| **A/V Sync (ภาพตรงปากอัตโนมัติ)** | มีตัวช่วย **Global Audio Sync Offset (`-10/0/+10/+25 ms`)** ในหน้า Native OBS Settings (ภาพและเสียงแยกท่อกัน) | **ภาพและเสียงมาในท่อ NDI เดียวกัน** (ซิงก์อัตโนมัติระดับ Timestamp) | **ภาพและเสียงมาในท่อเดียวกัน** (ซิงก์อัตโนมัติ) |
| **Alpha Channel (พื้นหลังโปร่งใส) / Multi-Camera Broadcast** | ไม่รองรับ (ออกแบบเฉพาะทางสำหรับ Dual-PC Gaming Stream) | **รองรับเต็มรูปแบบ** (ส่ง Scene โปร่งใส / PTZ / อุปกรณ์ Broadcast) | ไม่รองรับ Alpha ใน Screen Capture HX |
| **ความง่ายในการติดตั้ง & ใช้งานจริง** | **1-Click OBS Auto-Setup + เตือน Moonlight Audio อัตโนมัติ**<br>วันแรกลง 2 ชุด (Sunshine/Moonlight + PulseLink) แต่ใช้งานจริงทุกวันง่ายและนิ่งกว่ามาก | **ซับซ้อนในการจูน Wi-Fi/Windows 11**<br>ต้องลง OBS 2 เครื่อง + NDI 6 Runtime + DistroAV + จูน NDI Access Manager | **วันแรกลงชุดเดียวได้ภาพ+เสียงไว**<br>แต่พอจะแยก Discord/Spotify/VOD ต้องไปลง VoiceMeeter เพิ่มอยู่ดี |
| **ขนาดพื้นที่ติดตั้ง (Disk Footprint)** | **`2.37 MB` EXE + `1.02 MB` DLL** (+ ~40 MB Sunshine/Moonlight) | **~400–600 MB** (OBS x2 + NDI 6 Runtime + DistroAV) | **~250–400 MB** (NDI Tools + NDI 6 Runtime + DistroAV) |

---

## 2. กรณีศึกษาจริง: เครื่องเกม CPU 4 คอร์ + โน๊ตบุ๊คสตรีม RAM 8 GB บน Wi-Fi 6

ตัวอย่างสเปกยอดนิยมของสตรีมเมอร์ Dual-PC งบคุ้มค่า:
- **Gaming PC:** `Intel Core i7-6700 (4C/8T)` + `RTX 3060 (NVENC)` + `16 GB DDR4-2400` + **สาย LAN**
- **Streaming Laptop:** `ASUS Vivobook X1603ZA (i5-12500H + Intel UHD QuickSync)` + **`8 GB DDR4-3200 แถวเดียว`** + **`Intel Wi-Fi 6 AX201 (Link 400 Mbps, ไม่มีพอร์ต LAN)`**

```mermaid
flowchart LR
    subgraph GPC["Gaming PC (i7-6700 + RTX 3060 + LAN)"]
        S["Sunshine / Apollo (NVENC HEVC)"]
        PL["PulseLink Studio v2.1.0 (0.13% CPU, 0% GPU)"]
    end

    subgraph NET["Router to Wi-Fi 6 (Link 400 Mbps / Real ~200 Mbps)"]
        V["Moonlight HEVC: 25-35 Mbps"]
        A["PulseLink 4-Bus + Asymmetric XOR-2 FEC: ~6 Mbps"]
        R["Audio Return (OBS Alerts to Headset): 0 kbps idle"]
    end

    subgraph SPC["Streaming Laptop (i5-12500H + 8GB RAM + Intel QSV)"]
        MOBS["Moonlight OBS (D3D11VA Zero-Copy)"]
        PLOBS["PulseLink OBS Plugin v2.1.0 (0-Alloc, Native UI under 1 MB)"]
        QSV["OBS Output (Intel QuickSync H.264/HEVC)"]
        MOBS --> QSV
        PLOBS --> QSV
    end

    S --> V --> MOBS
    PL --> A --> PLOBS
    PLOBS --> R --> PL
```

### ทำไม PulseLink v2.1.0 + Moonlight OBS ถึงชนะขาดบนสเปกนี้?
1. **รอดตายบน CPU 4 คอร์ (`i7-6700`):** เกมยุคใหม่กิน CPU 4C/8T ไปแล้ว 75–100% การเปิด OBS + DistroAV บนเครื่องเกมจะแย่ง CPU ไป 15–30% จนเฟรมเรตตกและ 1% Low กระตุกทันที ขณะที่ Sunshine (NVENC) + PulseLink (`0.13%` CPU, `0.0000%` ตอนปิด OBS) แทบไม่แตะ CPU เกมเลย
2. **รอดตายบน Wi-Fi 6 (400 Mbps, ไม่มีพอร์ต LAN):** NDI High-Bandwidth กิน 130–150 Mbps ต่อเส้น (เกินท่อ Wi-Fi 6 จริงที่ต้องแชร์กับ Upload สตรีม) ทำให้กระตุกแน่นอน ส่วน Moonlight HEVC + PulseLink ใช้รวมแค่ ~40–55 Mbps พร้อม **Asymmetric Auto-FEC** ที่รู้ทันทีว่าโน๊ตบุ๊คต่อ Wi-Fi แม้เครื่องเกมจะต่อ LAN
3. **รอดตายบนโน๊ตบุ๊ค RAM 8 GB แถวเดียว:** หลังหัก Windows 11 จะเหลือ RAM ให้ OBS เพียง ~3–4 GB ตัว `pulselink-obs.dll` (`1.02 MB`) ใช้ `0 alloc/frame`, คืน RAM กล้อง (`3.7–8.3 MB`) ทันทีเมื่อซ่อนเกิน 5 วิ, และหน้าต่าง `Tools → PulseLink Settings` เป็น **Native Win32 Dialog (`< 1 MB` RAM)** ประหยัด RAM กว่าเว็บ/Electron/NDI Runtime หลายร้อย MB

---

## 3. ข้อดีและข้อเสียทั้งหมดของทั้ง 2 ฝั่ง (Honest Pros & Cons)

### PulseLink v2.1.0 + Moonlight OBS

**ข้อดี (Pros)**
- **เบาระดับขีดสุดทั้ง 2 เครื่อง:** Gaming PC กิน CPU `0.13%` (`0.0000%` Standby), GPU `0.0%`, RAM `~25 MB` — Streaming PC ปลั๊กอิน `1.02 MB`, `0 alloc/frame`, Native Settings Dialog `< 1 MB` RAM
- **แยกเสียง 4 แทร็ก + Private + Audio Return จบในตัว:** แยก `Game`, `Chat`, `Music / VOD` (ปิด VOD Track 2 ใน 1 คลิก), `Mic` (พร้อม RNNoise AI + PTT) และรับเสียง Alerts/TTS จาก OBS กลับเข้าหูฟังเครื่องเกมแบบไม่สะท้อน (`Self-PID Exclusion`) โดยไม่ต้องลง VoiceMeeter หรือ Virtual Audio Cable
- **ออกแบบมาเพื่อ Wi-Fi 6 และ Windows 11 โดยเฉพาะ:** มี Asymmetric Auto-FEC, DTX Silence Skip, Camera Latest-Frame Drop, Stale-Frame Skip และ `PLKH` เจาะ Public Wi-Fi Firewall
- **ตั้งค่าใน OBS ง่ายใน 1 คลิก:** กด `OBS → Tools → PulseLink Settings` → **`Auto-Setup OBS Sources (1-Click)`** พร้อมเตือนอัตโนมัติถ้าลืมปิดเสียงใน Moonlight Source

**ข้อเสีย / ข้อจำกัด (Cons)**
- **รองรับเฉพาะ Dual-PC เท่านั้น:** ออกแบบมาสำหรับ 1 เครื่องเล่นเกม + 1 เครื่องสตรีม (หากใช้คอมเครื่องเดียวทั้งเล่นและสตรีม ให้อ่านคู่มือ [Single-PC OBS Audio Guide](SINGLE-PC-OBS-AUDIO.md))
- **ต้องลง 2 ระบบร่วมกัน:** ภาพใช้ Sunshine/Apollo + Moonlight OBS, เสียงและกล้องใช้ PulseLink (วันแรกต้องจับคู่ PIN ของ Moonlight 1 ครั้ง)
- **ภาพและเสียงแยกท่อกัน:** แม้ความหน่วงจะใกล้เคียงกันมาก (~3–12 ms) แต่หากจูน Buffer ต่างกัน อาจต้องกดปรับ Global Audio Sync Offset ในหน้า Settings (มีปุ่ม `-10 / 0 / +10 / +25 ms` ให้แล้ว)
- **ไม่รองรับ Alpha Channel (พื้นหลังโปร่งใส)** และไม่ได้ออกแบบมาเพื่อเชื่อมต่อกล้อง Broadcast PTZ ระดับสตูดิโอโทรทัศน์

---

### OBS DistroAV (NDI 6)

**ข้อดี (Pros)**
- **ภาพและเสียงมาในท่อเดียว (Native A/V Sync):** ซิงก์ภาพ-เสียงในระดับ Timestamp อัตโนมัติ
- **รองรับ Alpha Channel และ Broadcast Ecosystem:** ส่ง Scene/Overlay โปร่งใสข้ามเครื่อง และทำงานร่วมกับกล้อง PTZ / Hardware Switcher ที่รองรับ NDI ได้
- **รับ-ส่งได้หลายทิศทางแบบยืดหยุ่น:** สร้าง Dedicated NDI Output ได้หลายตัวใน OBS

**ข้อเสีย (Cons)**
- **โหมด High-Bandwidth ใช้บน Wi-Fi ไม่รอด:** กิน 130–150 Mbps ต่อเส้น 1080p60 บังคับต้องเดินสาย Gigabit LAN เท่านั้น
- **กินสเปกเครื่องเกมหนักมากถ้าจะแยกเสียง:** เปิด OBS + DistroAV บนเครื่องเกมทำให้ FPS ตกหนัก แต่ถ้าหนีไปใช้ NDI Screen Capture HX ก็จะ **แยกเสียง Discord / Spotify / Game ไม่ได้เลย**
- **ขนาดใหญ่และกิน RAM เยอะ:** ต้องลง NDI 6 Runtime + NDI Tools + DistroAV (~250–600 MB) หนักเกินไปสำหรับโน๊ตบุ๊คสตรีม RAM 8 GB
- **ไม่มีตัวจัดการไมค์/แยกแอปในตัว:** ไม่มี RNNoise, ไม่มี PTT, ไม่มี Per-App Router, ไม่มี Auto-LED-Off สำหรับเว็บแคม
- **ปัญหา mDNS / RUDP บน Windows 11:** หลังอัปเดต Windows มักเจออาการหาเครื่องไม่เจอหรือกระตุก ต้องลง NDI Access Manager มาสลับเป็น Single-TCP เอง

---

## 4. สรุปสั้นๆ: เลือกใช้อะไรดี? (TL;DR Verdict)

### English Summary
- **Choose `PulseLink v2.1.0 + Moonlight OBS`** if you are a **Dual-PC Game Streamer** who wants maximum gaming FPS (especially on 4–6 core CPUs), an 8 GB streaming laptop or **Wi-Fi 6** setup, native 4-track audio splitting (`Game / Chat / Music VOD / Private`), zero-echo **OBS Audio Return** to your headset, built-in **RNNoise mic DSP**, and a **Gaming PC webcam bridge** without VoiceMeeter or Virtual Audio Cables.
- **Choose `DistroAV (NDI 6)`** only if both PCs are on **wired Gigabit LAN**, your Gaming PC has ample CPU/GPU headroom, and you require **Alpha Channel (transparent scenes)** or integration with **NDI PTZ broadcast cameras/switchers**.

### ภาษาไทย
- **เลือก `PulseLink v2.1.0 + Moonlight OBS` ทันที** ถ้าคุณเป็น **Dual-PC Game Streamer** ที่ต้องการ:
  - เฟรมเรตเกมไม่ตก (โดยเฉพาะ CPU 4–6 คอร์),
  - โน๊ตบุ๊คสตรีม RAM 8 GB หรือเชื่อมต่อผ่าน **Wi-Fi 6**,
  - แยกเสียง `Game / Chat / Music VOD / Private` + ฟังเสียง **OBS Alerts** ในหูฟังเกม + ใช้ **RNNoise + เว็บแคมเครื่องเกม** โดยไม่ต้องยุ่งกับ VoiceMeeter / Virtual Cable
- **เลือก `DistroAV (NDI 6)`** เฉพาะเมื่อคุณมี **Gigabit LAN ครบทุกเครื่อง**, เครื่องเกมมี CPU/GPU เหลือเฟือ, และจำเป็นต้องใช้ **Alpha Channel (พื้นหลังโปร่งใส)** หรือเชื่อมต่อกับอุปกรณ์ Broadcast / กล้อง PTZ ที่รองรับ NDI
