//! PulseLink ultra-low-latency LAN audio wire protocol.
//!
//! - `PLK1`: 48 kHz 16-bit PCM (5.0 ms = 240 samples/frame) + optional XOR-2 FEC parity
//! - `PLKH`: Outbound OBS -> Sender heartbeat + RTT timestamp echo (punches Public Wi-Fi Firewall)
//! - `PLKP`: Sender -> OBS pong carrying echoed timestamp for millisecond RTT calculation
//! - `PLKD`: LAN Auto-Discovery UDP broadcast beacon (port 48209)

pub const MAGIC_AUDIO: [u8; 4] = *b"PLK1";
pub const MAGIC_HELLO: [u8; 4] = *b"PLKH";
pub const MAGIC_PONG: [u8; 4] = *b"PLKP";
pub const MAGIC_DISCOVER: [u8; 4] = *b"PLKD";
pub const MAGIC_CAM: [u8; 4] = *b"PLKC";

pub const HEADER_SIZE: usize = 16;
pub const HELLO_SIZE: usize = 16;
pub const CAM_HEADER_SIZE: usize = 20;

pub const CAM_FLAG_PRIVACY_MUTED: u8 = 1 << 0;
pub const CAM_FLAG_MIRROR: u8 = 1 << 1;
pub const SAMPLE_RATE: u32 = 48_000;
pub const FRAME_SAMPLES: usize = 240; // 5.0 ms @ 48 kHz
pub const MAX_FRAME_SAMPLES: usize = 960; // 20.0 ms @ 48 kHz

pub const BUS_GAME: u8 = 0;
pub const BUS_CHAT: u8 = 1;
pub const BUS_MIC: u8 = 2;
pub const BUS_MUSIC: u8 = 3;
pub const BUS_RETURN: u8 = 4;

pub const FLAG_PCM: u8 = 0;
pub const FLAG_XOR_PARITY: u8 = 1;
pub const FLAG_DTX_SILENCE: u8 = 2;

/// Optional flags in byte 5 of `PLKH` hello packets (backward-compatible with v2.0.x where byte 5 == 0).
pub const HELLO_FLAG_WIFI: u8 = 1 << 0;

pub const DEFAULT_GAME_PORT: u16 = 48200;
pub const DEFAULT_CHAT_PORT: u16 = 48201;
pub const DEFAULT_MIC_PORT: u16 = 48202;
pub const DEFAULT_RETURN_PORT: u16 = 48203;
pub const DEFAULT_MUSIC_PORT: u16 = 48204;
pub const DEFAULT_DISCOVERY_PORT: u16 = 48209;
pub const DEFAULT_WEB_PORT: u16 = 48280;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketHeader {
    pub bus_id: u8,
    pub channels: u8,
    pub flags: u8,
    pub sample_rate: u32,
    pub seq: u32,
}

impl PacketHeader {
    #[inline]
    pub fn encode(&self, out: &mut [u8]) {
        debug_assert!(out.len() >= HEADER_SIZE);
        out[0..4].copy_from_slice(&MAGIC_AUDIO);
        out[4] = self.bus_id;
        out[5] = self.channels;
        out[6] = self.flags;
        out[7] = 0;
        out[8..12].copy_from_slice(&self.sample_rate.to_le_bytes());
        out[12..16].copy_from_slice(&self.seq.to_le_bytes());
    }

    #[inline]
    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < HEADER_SIZE || buf[0..4] != MAGIC_AUDIO {
            return None;
        }
        let channels = buf[5];
        if channels != 1 && channels != 2 {
            return None;
        }
        let sample_rate = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let seq = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        Some(Self {
            bus_id: buf[4],
            channels,
            flags: buf[6],
            sample_rate,
            seq,
        })
    }
}

/// 16-byte DTX silence keepalive packet (0-byte payload). Signals receiver to cleanly reset
/// jitter sequence without packet-loss penalty so the next sound frame plays instantaneously!
#[inline]
pub fn encode_dtx_keepalive(bus_id: u8, channels: u8, seq: u32) -> [u8; HEADER_SIZE] {
    let mut out = [0u8; HEADER_SIZE];
    PacketHeader {
        bus_id,
        channels,
        flags: FLAG_DTX_SILENCE,
        sample_rate: SAMPLE_RATE,
        seq,
    }
    .encode(&mut out);
    out
}

/// 16-byte OBS -> Sender heartbeat with sender-monotonic timestamp (us) for RTT calculation.
#[inline]
pub fn encode_hello(bus_id: u8, client_ts_us: u64) -> [u8; HELLO_SIZE] {
    encode_hello_with_flags(bus_id, 0, client_ts_us)
}

/// 16-byte OBS -> Sender heartbeat with optional link-capability flags (e.g. `HELLO_FLAG_WIFI`).
#[inline]
pub fn encode_hello_with_flags(bus_id: u8, flags: u8, client_ts_us: u64) -> [u8; HELLO_SIZE] {
    let mut out = [0u8; HELLO_SIZE];
    out[0..4].copy_from_slice(&MAGIC_HELLO);
    out[4] = bus_id;
    out[5] = flags;
    out[8..16].copy_from_slice(&client_ts_us.to_le_bytes());
    out
}

#[inline]
pub fn decode_hello(buf: &[u8]) -> Option<(u8, u64)> {
    let (bus, _flags, ts) = decode_hello_with_flags(buf)?;
    Some((bus, ts))
}

#[inline]
pub fn decode_hello_with_flags(buf: &[u8]) -> Option<(u8, u8, u64)> {
    if buf.len() < HELLO_SIZE || buf[0..4] != MAGIC_HELLO {
        return None;
    }
    let ts = u64::from_le_bytes(buf[8..16].try_into().ok()?);
    Some((buf[4], buf[5], ts))
}

/// 16-byte Sender -> OBS pong echoing the OBS timestamp for RTT measurement.
#[inline]
pub fn encode_pong(bus_id: u8, echoed_ts_us: u64) -> [u8; HELLO_SIZE] {
    let mut out = [0u8; HELLO_SIZE];
    out[0..4].copy_from_slice(&MAGIC_PONG);
    out[4] = bus_id;
    out[8..16].copy_from_slice(&echoed_ts_us.to_le_bytes());
    out
}

#[inline]
pub fn decode_pong(buf: &[u8]) -> Option<(u8, u64)> {
    if buf.len() < HELLO_SIZE || buf[0..4] != MAGIC_PONG {
        return None;
    }
    let ts = u64::from_le_bytes(buf[8..16].try_into().ok()?);
    Some((buf[4], ts))
}

/// LAN Auto-Discovery UDP beacon payload:
/// `PLKD|<role>|<hostname>|<game_port>|<chat_port>|<mic_port>|<web_port>`
/// Extended v2.1+ payload appends `|<music_port>|<return_port>|<link_type>` (backward-compatible).
pub fn encode_discovery_beacon(
    role: &str,
    hostname: &str,
    game_port: u16,
    chat_port: u16,
    mic_port: u16,
    web_port: u16,
) -> Vec<u8> {
    encode_discovery_beacon_v2(
        role,
        hostname,
        game_port,
        chat_port,
        mic_port,
        web_port,
        DEFAULT_MUSIC_PORT,
        DEFAULT_RETURN_PORT,
        "unknown",
    )
}

#[allow(clippy::too_many_arguments)]
pub fn encode_discovery_beacon_v2(
    role: &str,
    hostname: &str,
    game_port: u16,
    chat_port: u16,
    mic_port: u16,
    web_port: u16,
    music_port: u16,
    return_port: u16,
    link_type: &str,
) -> Vec<u8> {
    format!(
        "PLKD|{role}|{hostname}|{game_port}|{chat_port}|{mic_port}|{web_port}|{music_port}|{return_port}|{link_type}"
    )
    .into_bytes()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryBeacon {
    pub role: String,
    pub hostname: String,
    pub game_port: u16,
    pub chat_port: u16,
    pub mic_port: u16,
    pub web_port: u16,
    pub music_port: u16,
    pub return_port: u16,
    pub link_type: String,
}

pub fn decode_discovery_beacon(buf: &[u8]) -> Option<DiscoveryBeacon> {
    if buf.len() < 8 || &buf[0..4] != MAGIC_DISCOVER {
        return None;
    }
    let text = std::str::from_utf8(buf).ok()?;
    let mut p = text.split('|');
    if p.next()? != "PLKD" {
        return None;
    }
    let role = p.next()?.to_string();
    let hostname = p.next()?.to_string();
    let game_port = p.next()?.parse().ok()?;
    let chat_port = p.next()?.parse().ok()?;
    let mic_port = p.next()?.parse().ok()?;
    let web_port = p.next()?.parse().ok()?;
    let music_port = p
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_MUSIC_PORT);
    let return_port = p
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_RETURN_PORT);
    let link_type = p.next().unwrap_or("unknown").to_string();
    Some(DiscoveryBeacon {
        role,
        hostname,
        game_port,
        chat_port,
        mic_port,
        web_port,
        music_port,
        return_port,
        link_type,
    })
}

pub fn encode_pcm_packet(
    bus_id: u8,
    channels: u8,
    seq: u32,
    samples_f32: &[f32],
    out_buf: &mut Vec<u8>,
) {
    let payload_bytes = samples_f32.len() * 2;
    out_buf.clear();
    out_buf.resize(HEADER_SIZE + payload_bytes, 0);
    PacketHeader {
        bus_id,
        channels,
        flags: FLAG_PCM,
        sample_rate: SAMPLE_RATE,
        seq,
    }
    .encode(&mut out_buf[..HEADER_SIZE]);

    let mut idx = HEADER_SIZE;
    for &s in samples_f32 {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        let b = v.to_le_bytes();
        out_buf[idx] = b[0];
        out_buf[idx + 1] = b[1];
        idx += 2;
    }
}

pub fn encode_xor_parity(
    bus_id: u8,
    channels: u8,
    odd_seq: u32,
    payload_a: &[u8],
    payload_b: &[u8],
    out_buf: &mut Vec<u8>,
) {
    let len = payload_a.len().min(payload_b.len());
    out_buf.clear();
    out_buf.resize(HEADER_SIZE + len, 0);
    PacketHeader {
        bus_id,
        channels,
        flags: FLAG_XOR_PARITY,
        sample_rate: SAMPLE_RATE,
        seq: odd_seq,
    }
    .encode(&mut out_buf[..HEADER_SIZE]);
    for i in 0..len {
        out_buf[HEADER_SIZE + i] = payload_a[i] ^ payload_b[i];
    }
}

/// Bounded zero-drift jitter buffer with XOR-2 packet loss recovery.
pub struct JitterFecReceiver {
    slots: [Slot; 64],
    parities: [ParitySlot; 32],
    next_play_seq: Option<u32>,
    target_delay_ms: u32,
    frame_ms: u32,
    target_delay_frames: u32,
    max_delay_frames: u32,
    pub packets_received: u64,
    pub packets_recovered: u64,
    pub packets_lost: u64,
}

#[derive(Clone)]
struct Slot {
    seq: u32,
    valid: bool,
    channels: u8,
    data: Vec<u8>,
}

#[derive(Clone)]
struct ParitySlot {
    odd_seq: u32,
    valid: bool,
    channels: u8,
    data: Vec<u8>,
}

impl JitterFecReceiver {
    pub fn new(target_delay_ms: u32) -> Self {
        let clamped_ms = target_delay_ms.clamp(5, 60);
        let target_frames = ((clamped_ms + 2) / 5).max(1);
        let max_frames = (target_frames + 4).max(8);
        Self {
            slots: std::array::from_fn(|_| Slot {
                seq: 0,
                valid: false,
                channels: 2,
                data: Vec::with_capacity(MAX_FRAME_SAMPLES * 4),
            }),
            parities: std::array::from_fn(|_| ParitySlot {
                odd_seq: 0,
                valid: false,
                channels: 2,
                data: Vec::with_capacity(MAX_FRAME_SAMPLES * 4),
            }),
            next_play_seq: None,
            target_delay_ms: clamped_ms,
            frame_ms: 5,
            target_delay_frames: target_frames,
            max_delay_frames: max_frames,
            packets_received: 0,
            packets_recovered: 0,
            packets_lost: 0,
        }
    }

    fn recompute_delay_frames(&mut self) {
        let fms = self.frame_ms.clamp(5, 20);
        let target_frames = ((self.target_delay_ms + fms / 2) / fms).max(1);
        self.target_delay_frames = target_frames;
        self.max_delay_frames = (target_frames + 4).max(6);
    }

    pub fn set_delay_ms(&mut self, target_delay_ms: u32) {
        self.target_delay_ms = target_delay_ms.clamp(5, 60);
        self.recompute_delay_frames();
    }

    pub fn reset(&mut self) {
        for s in &mut self.slots {
            s.valid = false;
        }
        for p in &mut self.parities {
            p.valid = false;
        }
        self.next_play_seq = None;
    }

    pub fn push_packet(&mut self, hdr: PacketHeader, payload: &[u8]) {
        if hdr.flags == FLAG_DTX_SILENCE {
            // Sender entered DTX silence: cleanly reset playhead so next real audio resumes with 0 stutter!
            self.reset();
            return;
        }
        if payload.is_empty() || payload.len() > MAX_FRAME_SAMPLES * 4 {
            return;
        }
        if hdr.flags == FLAG_PCM {
            // Dynamically adapt jitter frame count to 5 / 10 / 20 ms packets
            let bpf = (hdr.channels as usize) * 2;
            if bpf > 0 {
                let samples = payload.len() / bpf;
                let detected_ms = ((samples as u32 * 1000) / SAMPLE_RATE).clamp(5, 20);
                if detected_ms != self.frame_ms {
                    self.frame_ms = detected_ms;
                    self.recompute_delay_frames();
                }
            }

            self.packets_received += 1;
            let idx = (hdr.seq as usize) & 63;
            let slot = &mut self.slots[idx];
            slot.seq = hdr.seq;
            slot.valid = true;
            slot.channels = hdr.channels;
            slot.data.clear();
            slot.data.extend_from_slice(payload);

            self.try_recover_pair(hdr.seq | 1);

            match self.next_play_seq {
                None => self.next_play_seq = Some(hdr.seq),
                Some(play) => {
                    let ahead = hdr.seq.wrapping_sub(play) as i32;
                    if ahead < -40 || ahead > 60 {
                        self.next_play_seq = Some(hdr.seq);
                    } else if ahead > self.max_delay_frames as i32 {
                        self.next_play_seq = Some(hdr.seq.wrapping_sub(self.target_delay_frames));
                    }
                }
            }
        } else if hdr.flags == FLAG_XOR_PARITY {
            let odd_seq = hdr.seq;
            let pidx = ((odd_seq >> 1) as usize) & 31;
            let pslot = &mut self.parities[pidx];
            pslot.odd_seq = odd_seq;
            pslot.valid = true;
            pslot.channels = hdr.channels;
            pslot.data.clear();
            pslot.data.extend_from_slice(payload);

            self.try_recover_pair(odd_seq);
        }
    }

    fn try_recover_pair(&mut self, odd_seq: u32) {
        if odd_seq == 0 {
            return;
        }
        let even_seq = odd_seq - 1;
        let pidx = ((odd_seq >> 1) as usize) & 31;
        if !self.parities[pidx].valid || self.parities[pidx].odd_seq != odd_seq {
            return;
        }
        let eidx = (even_seq as usize) & 63;
        let oidx = (odd_seq as usize) & 63;
        let has_even = self.slots[eidx].valid && self.slots[eidx].seq == even_seq;
        let has_odd = self.slots[oidx].valid && self.slots[oidx].seq == odd_seq;

        if has_even && !has_odd {
            let len = self.parities[pidx].data.len().min(self.slots[eidx].data.len());
            let recovered: Vec<u8> = (0..len)
                .map(|i| self.parities[pidx].data[i] ^ self.slots[eidx].data[i])
                .collect();
            let ch = self.parities[pidx].channels;
            let dst = &mut self.slots[oidx];
            dst.seq = odd_seq;
            dst.valid = true;
            dst.channels = ch;
            dst.data = recovered;
            self.packets_recovered += 1;
        } else if !has_even && has_odd {
            let len = self.parities[pidx].data.len().min(self.slots[oidx].data.len());
            let recovered: Vec<u8> = (0..len)
                .map(|i| self.parities[pidx].data[i] ^ self.slots[oidx].data[i])
                .collect();
            let ch = self.parities[pidx].channels;
            let dst = &mut self.slots[eidx];
            dst.seq = even_seq;
            dst.valid = true;
            dst.channels = ch;
            dst.data = recovered;
            self.packets_recovered += 1;
        }
    }

    pub fn pop_frame(&mut self, latest_rx_seq: u32) -> Option<(u8, Vec<u8>)> {
        let mut out = Vec::new();
        let ch = self.pop_frame_into(latest_rx_seq, &mut out)?;
        Some((ch, out))
    }

    /// Zero-allocation hot-path frame pop reusing caller's buffer.
    pub fn pop_frame_into(&mut self, latest_rx_seq: u32, out: &mut Vec<u8>) -> Option<u8> {
        let play = self.next_play_seq?;
        let ahead = latest_rx_seq.wrapping_sub(play) as i32;
        if ahead < self.target_delay_frames as i32 {
            return None;
        }
        let idx = (play as usize) & 63;
        self.next_play_seq = Some(play.wrapping_add(1));

        if self.slots[idx].valid && self.slots[idx].seq == play {
            self.slots[idx].valid = false;
            out.clear();
            out.extend_from_slice(&self.slots[idx].data);
            Some(self.slots[idx].channels)
        } else {
            self.packets_lost += 1;
            None
        }
    }
}

/// Binary frame header for TCP camera bridge (`GET /stream/cam` on `:48280`).
/// Total 20 bytes, followed immediately by `payload_len` bytes of MJPEG (or 0 bytes when privacy muted).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CamFrameHeader {
    pub flags: u8,
    pub width: u16,
    pub height: u16,
    pub fps: u16,
    pub sync_offset_ms: i16,
    pub payload_len: u32,
}

impl CamFrameHeader {
    #[inline]
    pub fn encode(&self) -> [u8; CAM_HEADER_SIZE] {
        let mut out = [0u8; CAM_HEADER_SIZE];
        out[0..4].copy_from_slice(&MAGIC_CAM);
        out[4] = self.flags;
        out[5] = 0;
        out[6..8].copy_from_slice(&self.width.to_le_bytes());
        out[8..10].copy_from_slice(&self.height.to_le_bytes());
        out[10..12].copy_from_slice(&self.fps.to_le_bytes());
        out[12..14].copy_from_slice(&self.sync_offset_ms.to_le_bytes());
        out[14..16].copy_from_slice(&0u16.to_le_bytes());
        out[16..20].copy_from_slice(&self.payload_len.to_le_bytes());
        out
    }

    #[inline]
    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < CAM_HEADER_SIZE || buf[0..4] != MAGIC_CAM {
            return None;
        }
        Some(Self {
            flags: buf[4],
            width: u16::from_le_bytes([buf[6], buf[7]]),
            height: u16::from_le_bytes([buf[8], buf[9]]),
            fps: u16::from_le_bytes([buf[10], buf[11]]),
            sync_offset_ms: i16::from_le_bytes([buf[12], buf[13]]),
            payload_len: u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]),
        })
    }

    #[inline]
    pub fn is_privacy_muted(&self) -> bool {
        (self.flags & CAM_FLAG_PRIVACY_MUTED) != 0
    }

    #[inline]
    pub fn is_mirrored(&self) -> bool {
        (self.flags & CAM_FLAG_MIRROR) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pcm_roundtrip_and_xor_fec_recovery() {
        let mut p0 = Vec::new();
        let mut p1 = Vec::new();
        let mut pf = Vec::new();
        let s0 = vec![0.25f32; FRAME_SAMPLES * 2];
        let s1 = vec![-0.5f32; FRAME_SAMPLES * 2];
        encode_pcm_packet(BUS_GAME, 2, 10, &s0, &mut p0);
        encode_pcm_packet(BUS_GAME, 2, 11, &s1, &mut p1);
        encode_xor_parity(BUS_GAME, 2, 11, &p0[HEADER_SIZE..], &p1[HEADER_SIZE..], &mut pf);

        let mut rx = JitterFecReceiver::new(10);
        // Simulate packet 10 lost! Push only packet 11 + parity + packet 12 + packet 13
        let h1 = PacketHeader::decode(&p1).unwrap();
        let hf = PacketHeader::decode(&pf).unwrap();
        rx.push_packet(h1, &p1[HEADER_SIZE..]);
        rx.push_packet(hf, &pf[HEADER_SIZE..]);
        assert_eq!(rx.packets_recovered, 1);

        // Verify packet 10 was recovered accurately
        let idx10 = 10usize & 63;
        assert!(rx.slots[idx10].valid && rx.slots[idx10].seq == 10);
        assert_eq!(rx.slots[idx10].data, p0[HEADER_SIZE..]);
    }

    #[test]
    fn test_hello_pong_and_discovery() {
        let h = encode_hello(BUS_MIC, 123_456_789);
        assert_eq!(decode_hello(&h), Some((BUS_MIC, 123_456_789)));
        let hw = encode_hello_with_flags(BUS_MUSIC, HELLO_FLAG_WIFI, 999_888);
        assert_eq!(
            decode_hello_with_flags(&hw),
            Some((BUS_MUSIC, HELLO_FLAG_WIFI, 999_888))
        );
        let p = encode_pong(BUS_RETURN, 123_456_789);
        assert_eq!(decode_pong(&p), Some((BUS_RETURN, 123_456_789)));

        // Legacy v2.0.x 7-field beacon remains backward-compatible
        let legacy = b"PLKD|sender|OLD-PC|48200|48201|48202|48280";
        let dl = decode_discovery_beacon(legacy).unwrap();
        assert_eq!(dl.hostname, "OLD-PC");
        assert_eq!(dl.music_port, DEFAULT_MUSIC_PORT);
        assert_eq!(dl.return_port, DEFAULT_RETURN_PORT);
        assert_eq!(dl.link_type, "unknown");

        // v2.1.0 10-field beacon carries Music/Return ports and Wi-Fi/LAN link type
        let b = encode_discovery_beacon_v2(
            "sender",
            "GAMING-PC",
            48200,
            48201,
            48202,
            48280,
            48204,
            48203,
            "lan",
        );
        let d = decode_discovery_beacon(&b).unwrap();
        assert_eq!(d.role, "sender");
        assert_eq!(d.hostname, "GAMING-PC");
        assert_eq!(d.game_port, 48200);
        assert_eq!(d.web_port, 48280);
        assert_eq!(d.music_port, 48204);
        assert_eq!(d.return_port, 48203);
        assert_eq!(d.link_type, "lan");
    }

    #[test]
    fn test_cam_frame_header_roundtrip() {
        let hdr = CamFrameHeader {
            flags: CAM_FLAG_MIRROR,
            width: 1280,
            height: 720,
            fps: 30,
            sync_offset_ms: -45,
            payload_len: 42_310,
        };
        let enc = hdr.encode();
        let dec = CamFrameHeader::decode(&enc).unwrap();
        assert_eq!(dec, hdr);
        assert!(dec.is_mirrored());
        assert!(!dec.is_privacy_muted());
    }

    #[test]
    fn test_10ms_20ms_frames_and_dtx_wakeup() {
        let mut rx = JitterFecReceiver::new(10);
        let mut pkt = Vec::new();
        // 10 ms stereo = 480 frames * 2 ch = 960 floats -> 1920 bytes
        let s10 = vec![0.3f32; 480 * 2];
        encode_pcm_packet(BUS_GAME, 2, 100, &s10, &mut pkt);
        let h1 = PacketHeader::decode(&pkt).unwrap();
        rx.push_packet(h1, &pkt[HEADER_SIZE..]);
        encode_pcm_packet(BUS_GAME, 2, 101, &s10, &mut pkt);
        let h2 = PacketHeader::decode(&pkt).unwrap();
        rx.push_packet(h2, &pkt[HEADER_SIZE..]);
        let mut out = Vec::new();
        assert_eq!(rx.pop_frame_into(101, &mut out), Some(2));
        assert_eq!(out.len(), 1920);

        // Send DTX silence keepalive -> resets playhead cleanly, next frame after gap has 0 lost packets!
        let dtx = encode_dtx_keepalive(BUS_GAME, 2, 102);
        let hd = PacketHeader::decode(&dtx).unwrap();
        rx.push_packet(hd, &[]);
        encode_pcm_packet(BUS_GAME, 2, 500, &s10, &mut pkt);
        let h3 = PacketHeader::decode(&pkt).unwrap();
        rx.push_packet(h3, &pkt[HEADER_SIZE..]);
        encode_pcm_packet(BUS_GAME, 2, 501, &s10, &mut pkt);
        let h4 = PacketHeader::decode(&pkt).unwrap();
        rx.push_packet(h4, &pkt[HEADER_SIZE..]);
        assert_eq!(rx.pop_frame_into(501, &mut out), Some(2));
        assert_eq!(rx.packets_lost, 0);
    }
}
