# คู่มือแยกเสียงรายโปรแกรมเข้า OBS สำหรับคอมเครื่องเดียว (Single-PC OBS Audio Guide)

> [!WARNING]
> **สำคัญ — PulseLink รองรับเฉพาะ Dual-PC เท่านั้น! (Dual-PC ONLY)**
> - **PulseLink ออกแบบมาสำหรับระบบ 2 เครื่อง (Dual-PC):** เครื่องที่ 1 เล่นเกม (`PulseLinkStudio.exe`) → ส่งภาพและเสียงข้ามวง LAN ไปยัง เครื่องที่ 2 ที่รัน OBS ยิงสตรีม (`pulselink-obs.dll`)
> - **ไม่รองรับการใช้งานแบบคอมเครื่องเดียว (Single-PC)** ที่ทั้งเล่นเกมและเปิด OBS ยิงสตรีมบนเครื่องเดียวกัน เพราะ OBS Studio มีระบบดักเสียงรายโปรแกรมในตัวอยู่แล้ว (**`Application Audio Capture (BETA)`**) การลง PulseLink บนเครื่องเดียวจึงไม่จำเป็นและผิดวัตถุประสงค์
>
> **Important — PulseLink is for Dual-PC setups ONLY!**
> PulseLink bridges audio and webcam from a **Gaming PC** to a separate **Streaming PC** over LAN. If you game and stream on a **single PC**, do **not** use PulseLink — use OBS Studio's native **`Application Audio Capture (BETA)`** shown below instead.

---

## วิธีคัดแยกเสียงทีละโปรแกรมเข้า OBS สำหรับคอมเครื่องเดียว (ภาษาไทย + ชื่อเมนู OBS ภาษาอังกฤษ)

> *(หมายเหตุ: ชื่อเมนู OBS ด้านล่างใช้ชื่อภาษาอังกฤษตรงตามตัวโปรแกรม OBS เช่น `Application Audio Capture (BETA)` เพื่อความชัดเจนและไม่งงเวลาเทียบกับคู่มือสากล)*

### ขั้นตอนที่ 1: ปิดเสียงรวมทั้งเครื่องก่อน (`Desktop Audio -> Disabled`) เพื่อกันเสียงซ้อน
1. เปิด **OBS Studio** → กด **`Settings`** (มุมขวาล่าง)
2. ไปที่แท็บ **`Audio`**
3. ในหัวข้อ **`Global Audio Devices`**:
   - ช่อง **`Desktop Audio`** ให้เปลี่ยนเป็น **`Disabled`**
   - ช่อง **`Desktop Audio 2`** ให้เปลี่ยนเป็น **`Disabled`**
   - ช่อง **`Mic/Auxiliary Audio`** เลือกไมโครโฟนของคุณตามปกติ
4. กด **`Apply`** → **`OK`**

> **ทำไมต้องปิด `Desktop Audio`?** เพราะถ้าเปิดไว้ OBS จะดูดเสียงทุกอย่างในคอมเข้าไปด้วย พอเราเพิ่มเสียงเกมหรือ Discord แยกต่างหาก เสียงจะดังเบิ้ล 2 เท่าทันที

---

### ขั้นตอนที่ 2: คัดเสียงทีละโปรแกรมด้วย `Application Audio Capture (BETA)`
1. เปิดเกม, Discord, Spotify หรือโปรแกรมที่ต้องการให้เสียงเข้าสตรีมไว้ก่อน (เพื่อให้เห็นหน้าต่างโปรแกรมในรายการ)
2. ที่กล่อง **`Sources`** ใน OBS → กดปุ่ม **`+`**
3. เลือก **`Application Audio Capture (BETA)`**
4. ตั้งชื่อให้จำง่าย เช่น `Audio - Game`, `Audio - Discord`, `Audio - Spotify` แล้วกด **`OK`**
5. ในหน้าต่าง Properties ของ Source นั้น:
   - ช่อง **`Window`**: เลือกหน้าต่างของโปรแกรมที่ต้องการ (เช่น `[VALORANT.exe]: VALORANT` หรือ `[Discord.exe]: Discord`)
   - ช่อง **`Window Match Priority`**: แนะนำเลือก **`Match title, otherwise find window of same executable`** (หากเกมเปลี่ยนชื่อหน้าต่างระหว่างเล่น OBS จะยังจับเสียงจากไฟล์ `.exe` เดิมให้ต่อเนื่อง)
6. กด **`OK`** แล้วทำซ้ำสำหรับแต่ละโปรแกรมที่อยากให้คนดูได้ยินใน **`Audio Mixer`**

---

### ขั้นตอนที่ 3: โปรแกรมที่ "ไม่อยากให้เข้าสตรีม" (Private)
- **วิธีทำ:** **ไม่ต้อง** สร้าง Source `Application Audio Capture (BETA)` สำหรับโปรแกรมนั้น!
- เพราะเราปิด **`Desktop Audio = Disabled`** ไปแล้วในขั้นตอนที่ 1 ดังนั้นโปรแกรมใดที่ไม่ได้ถูกเลือกเข้ามา เสียงจะดังเฉพาะในหูฟังของคุณ **ไม่มีวันหลุดเข้าสตรีมเด็ดขาด**

---

### ขั้นตอนที่ 4: แยกเสียงเพลงให้คนดูไลฟ์ได้ยิน แต่ไม่ติดในคลิปย้อนหลัง (Twitch VOD Track)
1. กด **`Settings`** → **`Output`** → แท็บ **`Streaming`**
2. ติ๊กเปิด **`Twitch VOD Track`** แล้วเลือก Track **`2`** → กด **`Apply`** → **`OK`**
3. คลิกขวาที่กล่อง **`Audio Mixer`** (หรือกดไอคอนเฟืองข้างแหล่งเสียง) → เลือก **`Advanced Audio Properties`**
4. ในตารางคอลัมน์ **`Tracks`**:
   - **เกม (`Audio - Game`), Discord, ไมค์ (`Mic/Aux`):** ติ๊กทั้ง Track **`1`** และ **`2`**
   - **เพลง (`Audio - Spotify`):** ติ๊กเฉพาะ Track **`1`** และ **เอาติ๊กถูก Track `2` ออก**
   - ผลลัพธ์: คนดูสดได้ยินเสียงเพลงผ่าน Track `1` แต่คลิปย้อนหลัง (VOD Track `2`) จะปลอดเสียงเพลง!

---

### ขั้นตอนที่ 5: เปิด AI ตัดเสียงรบกวนไมค์ใน OBS (สำหรับคอมเครื่องเดียว)
1. ใน **`Audio Mixer`** ที่ช่อง **`Mic/Aux`** กดไอคอนจุด 3 จุด (หรือรูปเฟือง) → **`Filters`**
2. กด **`+`** → เลือก **`Noise Suppression`** → กด **`OK`**
3. ช่อง **`Method`** เลือก **`RNNoise (good quality, more CPU usage)`** → กด **`Close`**

---

## English Guide: Single-PC Per-App Audio Isolation in OBS Studio

If you play and stream on **one PC**, follow these 5 steps instead of installing PulseLink:

1. **Disable Global Desktop Audio:** Open **`Settings`** → **`Audio`** → under **`Global Audio Devices`**, set **`Desktop Audio`** and **`Desktop Audio 2`** to **`Disabled`**. Keep **`Mic/Auxiliary Audio`** set to your microphone.
2. **Capture Apps Individually:** In **`Sources`**, click **`+`** → **`Application Audio Capture (BETA)`** once for each app you want on stream (`Game`, `Discord`, `Spotify`). Select the target app in **`Window`**, and set **`Window Match Priority`** to **`Match title, otherwise find window of same executable`**.
3. **Keep Private Apps Off-Stream:** Any app without an **`Application Audio Capture (BETA)`** source stays strictly in your headphones.
4. **Exclude Music from VODs:** In **`Settings`** → **`Output`** → **`Streaming`**, enable **`Twitch VOD Track`** = **`2`**. Then open **`Advanced Audio Properties`** and uncheck Track **`2`** on your Music source (keep Track **`1`** checked).
5. **Mic Noise Suppression:** On **`Mic/Aux`**, open **`Filters`** → **`+`** → **`Noise Suppression`** → choose **`RNNoise (good quality, more CPU usage)`**.
