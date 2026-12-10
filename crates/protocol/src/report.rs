use crate::dpi::{decode_dpi, encode_dpi, DpiError};
use crate::{checksum_into, checksum_ok};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReportError {
    #[error("expected {expected} bytes, got {got}")]
    Length { expected: usize, got: usize },
    #[error("expected report id {expected:#04x}, got {got:#04x}")]
    ReportId { expected: u8, got: u8 },
    #[error("checksum mismatch in report {0:#04x}")]
    Checksum(u8),
    #[error(transparent)]
    Dpi(#[from] DpiError),
    #[error("stage {0} is out of range (1..=8)")]
    Stage(u8),
    #[error("{0} out of range {1}..={2}")]
    Range(&'static str, i64, i64),
}

fn check_header(buf: &[u8], id: u8, len: usize) -> Result<(), ReportError> {
    if buf.len() != len {
        return Err(ReportError::Length {
            expected: len,
            got: buf.len(),
        });
    }
    if buf[0] != id {
        return Err(ReportError::ReportId {
            expected: id,
            got: buf[0],
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PollingRate {
    Hz125,
    Hz250,
    Hz500,
    Hz1000,
}

impl PollingRate {
    pub const ALL: [PollingRate; 4] = [Self::Hz125, Self::Hz250, Self::Hz500, Self::Hz1000];

    pub fn code(self) -> u8 {
        match self {
            Self::Hz125 => 0x08,
            Self::Hz250 => 0x04,
            Self::Hz500 => 0x02,
            Self::Hz1000 => 0x01,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.code() == code)
    }

    pub fn hz(self) -> u16 {
        match self {
            Self::Hz125 => 125,
            Self::Hz250 => 250,
            Self::Hz500 => 500,
            Self::Hz1000 => 1000,
        }
    }

    pub fn from_hz(hz: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.hz() == hz)
    }

    pub fn to_bytes(self) -> [u8; 9] {
        [0x06, 0x09, 0x01, self.code(), !self.code(), 0, 0, 0, 0]
    }

    pub fn from_bytes(buf: &[u8]) -> Result<Self, ReportError> {
        check_header(buf, 0x06, 9)?;
        if buf[4] != !buf[3] {
            return Err(ReportError::Checksum(0x06));
        }
        Self::from_code(buf[3]).ok_or(ReportError::Checksum(0x06))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stage {
    pub code: u8,
    pub enabled: bool,
    pub color: [u8; 3],
    pub high_flag: u8,
}

impl Stage {
    pub fn dpi(&self, high_mask: u8, index: usize) -> Option<u16> {
        let high = (high_mask >> index) & 1 == 1;
        decode_dpi(self.code, high)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpiBlock {
    pub angle_snap: bool,
    pub ripple_control: bool,
    pub active_stage: u8,
    pub stages: [Stage; 8],
    pub high_mask: u8,
    pub reserved: [u8; 4],
}

impl DpiBlock {
    pub const LEN: usize = 56;
    pub const CHECKSUM_END: usize = 50;

    pub fn default_r1() -> Self {
        const COLORS: [[u8; 3]; 8] = [
            [0xFF, 0x00, 0x00],
            [0x00, 0xFF, 0x00],
            [0x00, 0x00, 0xFF],
            [0xFF, 0xFF, 0x00],
            [0x00, 0xFF, 0xFF],
            [0xFF, 0x00, 0xFF],
            [0xFF, 0x40, 0x00],
            [0xFF, 0xFF, 0xFF],
        ];
        let mut stages = [Stage {
            code: 0x12,
            enabled: false,
            color: [0; 3],
            high_flag: 0,
        }; 8];
        for (i, stage) in stages.iter_mut().enumerate() {
            stage.enabled = i < 6;
            stage.color = COLORS[i];
        }
        Self {
            angle_snap: false,
            ripple_control: true,
            active_stage: 1,
            stages,
            high_mask: 0,
            reserved: [0; 4],
        }
    }

    pub fn set_stage_dpi(&mut self, index: u8, dpi: u16) -> Result<(), ReportError> {
        if !(1..=8).contains(&index) {
            return Err(ReportError::Stage(index));
        }
        let (code, high) = encode_dpi(dpi)?;
        let slot = &mut self.stages[index as usize - 1];
        slot.code = code;
        slot.high_flag = u8::from(high && dpi <= 12_000);
        let bit = 1u8 << (index - 1);
        if high {
            self.high_mask |= bit;
        } else {
            self.high_mask &= !bit;
        }
        Ok(())
    }

    pub fn stage_dpi(&self, index: u8) -> Option<u16> {
        let i = usize::from(index).checked_sub(1)?;
        self.stages.get(i)?.dpi(self.high_mask, i)
    }

    pub fn active_dpi(&self) -> Option<u16> {
        self.stage_dpi(self.active_stage)
    }

    pub fn enabled_count(&self) -> usize {
        self.stages.iter().filter(|s| s.enabled).count()
    }

    pub fn to_bytes(&self) -> [u8; Self::LEN] {
        let mut b = [0u8; Self::LEN];
        b[0] = 0x04;
        b[1] = Self::LEN as u8;
        b[2] = 0x01;
        b[3] = u8::from(self.angle_snap);
        b[4] = u8::from(self.ripple_control);
        b[5] = self
            .stages
            .iter()
            .enumerate()
            .fold(0u8, |acc, (i, s)| acc | (u8::from(s.enabled) << i));
        b[6] = self.high_mask;
        b[7] = self.high_mask;
        for (i, stage) in self.stages.iter().enumerate() {
            b[8 + i] = stage.code;
        }
        for (i, stage) in self.stages.iter().enumerate() {
            b[16 + i] = stage.high_flag;
        }
        b[24] = self.active_stage;
        for (i, stage) in self.stages.iter().enumerate() {
            b[25 + i * 3..28 + i * 3].copy_from_slice(&stage.color);
        }
        b[49] = 0x02;
        checksum_into(&mut b, Self::CHECKSUM_END);
        b[52..56].copy_from_slice(&self.reserved);
        b
    }

    pub fn from_bytes(buf: &[u8]) -> Result<Self, ReportError> {
        check_header(buf, 0x04, Self::LEN)?;
        if !checksum_ok(buf, Self::CHECKSUM_END) {
            return Err(ReportError::Checksum(0x04));
        }
        let enable_mask = buf[5];
        let high_mask = buf[6];
        let mut stages = [Stage {
            code: 0,
            enabled: false,
            color: [0; 3],
            high_flag: 0,
        }; 8];
        for (i, stage) in stages.iter_mut().enumerate() {
            stage.code = buf[8 + i];
            stage.enabled = (enable_mask >> i) & 1 == 1;
            stage.high_flag = buf[16 + i];
            stage.color.copy_from_slice(&buf[25 + i * 3..28 + i * 3]);
        }
        Ok(Self {
            angle_snap: buf[3] != 0,
            ripple_control: buf[4] != 0,
            active_stage: buf[24],
            stages,
            high_mask,
            reserved: [buf[52], buf[53], buf[54], buf[55]],
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum LightMode {
    Off = 1,
    Static = 2,
    Breathing = 3,
    Neon = 4,
    ColourBreathing = 5,
    StaticDpi = 6,
    BreathingDpi = 7,
    RainbowWave = 8,
    Lightning = 9,
    StaticMixed = 10,
    Marquee = 11,
    Marquee2 = 12,
}

impl LightMode {
    pub const ALL: [LightMode; 12] = [
        Self::Off,
        Self::Static,
        Self::Breathing,
        Self::Neon,
        Self::ColourBreathing,
        Self::StaticDpi,
        Self::BreathingDpi,
        Self::RainbowWave,
        Self::Lightning,
        Self::StaticMixed,
        Self::Marquee,
        Self::Marquee2,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|m| *m as u8 == v)
    }

    pub fn index(self) -> usize {
        self as usize - 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerBlock {
    pub mode: LightMode,
    pub speed: u8,
    pub brightness: u8,
    pub color: [u8; 3],
    pub sleep_min: u8,
    pub deep_sleep_min: u8,
    pub debounce_ms: u8,
}

impl PowerBlock {
    pub const LEN: usize = 15;
    pub const CHECKSUM_END: usize = 11;

    pub fn default_r1() -> Self {
        Self {
            mode: LightMode::BreathingDpi,
            speed: 6,
            brightness: 8,
            color: [0x00, 0xFF, 0x00],
            sleep_min: 1,
            deep_sleep_min: 10,
            debounce_ms: 4,
        }
    }

    fn validate(&self) -> Result<(), ReportError> {
        if !(4..=8).contains(&self.speed) {
            return Err(ReportError::Range("speed", 4, 8));
        }
        if !(1..=8).contains(&self.brightness) {
            return Err(ReportError::Range("brightness", 1, 8));
        }
        if !(1..=60).contains(&self.sleep_min) {
            return Err(ReportError::Range("sleep time", 1, 60));
        }
        if !(1..=60).contains(&self.deep_sleep_min) {
            return Err(ReportError::Range("deep sleep", 1, 60));
        }
        if !(2..=25).contains(&self.debounce_ms) {
            return Err(ReportError::Range("debounce", 2, 25));
        }
        Ok(())
    }

    pub fn to_bytes(&self) -> Result<[u8; Self::LEN], ReportError> {
        self.validate()?;
        let mut b = [0u8; Self::LEN];
        b[0] = 0x05;
        b[1] = Self::LEN as u8;
        b[2] = 0x01;
        b[3] = (self.mode as u8) << 4;
        b[4] = (self.deep_sleep_min & 0xF0) | (9 - self.speed);
        b[5] = ((self.deep_sleep_min & 0x0F) << 4) | (self.brightness & 0x0F);
        b[6..9].copy_from_slice(&self.color);
        b[9] = self.sleep_min;
        b[10] = self.debounce_ms;
        checksum_into(&mut b, Self::CHECKSUM_END);
        Ok(b)
    }

    pub fn from_bytes(buf: &[u8]) -> Result<Self, ReportError> {
        check_header(buf, 0x05, Self::LEN)?;
        if !checksum_ok(buf, Self::CHECKSUM_END) {
            return Err(ReportError::Checksum(0x05));
        }
        Ok(Self {
            mode: LightMode::from_u8(buf[3] >> 4).ok_or(ReportError::Checksum(0x05))?,
            speed: 9 - (buf[4] & 0x0F),
            brightness: buf[5] & 0x0F,
            color: [buf[6], buf[7], buf[8]],
            sleep_min: buf[9],
            deep_sleep_min: (buf[4] & 0xF0) | (buf[5] >> 4),
            debounce_ms: buf[10],
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buttons {
    pub entries: [[u8; 3]; 18],
}

impl Buttons {
    pub const LEN: usize = 59;
    pub const CHECKSUM_END: usize = 57;
    pub const SLOTS: usize = 18;
    pub const MIRROR_FROM: usize = 16;

    pub fn default_r1() -> Self {
        let mut entries = [[0x01u8, 0x00, 0x00]; 18];
        entries[0] = [0x02, 0x00, 0x00];
        entries[1] = [0x03, 0x00, 0x00];
        entries[2] = [0x04, 0x00, 0x00];
        entries[3] = [0x0D, 0x00, 0x00];
        entries[4] = [0x3C, 0x00, 0x00];
        entries[6] = [0x06, 0x00, 0x00];
        entries[7] = [0x05, 0x00, 0x00];
        entries[16] = [0x0A, 0x00, 0x00];
        entries[17] = [0x09, 0x00, 0x00];
        Self { entries }
    }

    pub fn has_left_click(&self) -> bool {
        self.entries.iter().any(|e| e[0] == 0x02)
    }

    pub fn to_bytes(&self) -> [u8; Self::LEN] {
        let mut b = [0u8; Self::LEN];
        b[0] = 0x08;
        b[1] = Self::LEN as u8;
        b[2] = 0x01;
        for (i, entry) in self.entries.iter().enumerate() {
            let wire = if i >= Self::MIRROR_FROM {
                Self::SLOTS - 1 + Self::MIRROR_FROM - i
            } else {
                i
            };
            b[3 + wire * 3..6 + wire * 3].copy_from_slice(entry);
        }
        checksum_into(&mut b, Self::CHECKSUM_END);
        b
    }

    pub fn from_bytes(buf: &[u8]) -> Result<Self, ReportError> {
        check_header(buf, 0x08, Self::LEN)?;
        if !checksum_ok(buf, Self::CHECKSUM_END) {
            return Err(ReportError::Checksum(0x08));
        }
        let mut entries = [[0u8; 3]; 18];
        for (i, entry) in entries.iter_mut().enumerate() {
            entry.copy_from_slice(&buf[3 + i * 3..6 + i * 3]);
        }
        Ok(Self { entries })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadRequest {
    pub report: u8,
    pub len: u8,
    pub flag: u8,
}

impl ReadRequest {
    pub fn new(report: u8, len: u8, flag: u8) -> Self {
        Self { report, len, flag }
    }

    pub fn to_bytes(self) -> [u8; 8] {
        [0xA0, self.report, self.len, 0x00, self.flag, 0x00, 0x00, 0x00]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    Dpi(DpiBlock),
    Power(PowerBlock),
    Polling(PollingRate),
    Buttons(Buttons),
    ReadRequest(ReadRequest),
}

impl Report {
    pub fn id(&self) -> u8 {
        match self {
            Self::Dpi(_) => 0x04,
            Self::Power(_) => 0x05,
            Self::Polling(_) => 0x06,
            Self::Buttons(_) => 0x08,
            Self::ReadRequest(_) => 0xA0,
        }
    }

    pub fn to_vec(&self) -> Result<Vec<u8>, ReportError> {
        match self {
            Self::Dpi(b) => Ok(b.to_bytes().to_vec()),
            Self::Power(b) => Ok(b.to_bytes()?.to_vec()),
            Self::Polling(p) => Ok(p.to_bytes().to_vec()),
            Self::Buttons(b) => Ok(b.to_bytes().to_vec()),
            Self::ReadRequest(r) => Ok(r.to_bytes().to_vec()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE_DPI: [u8; 56] = [
        0x04, 0x38, 0x01, 0x00, 0x01, 0x3F, 0x00, 0x00, 0x06, 0x06, 0x06, 0x06, 0x06, 0x06, 0x01,
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0xFF, 0x00, 0x00, 0x00, 0xFF,
        0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0x40,
        0x00, 0xFF, 0xFF, 0xFF, 0x02, 0x0D, 0x9E, 0x00, 0x00, 0x00, 0x00,
    ];

    const LIVE_POWER: [u8; 15] = [
        0x05, 0x0F, 0x01, 0x70, 0x03, 0xA8, 0x00, 0xFF, 0x00, 0x01, 0x04, 0x02, 0x1F, 0x00, 0x00,
    ];

    const LIVE_POLLING: [u8; 9] = [0x06, 0x09, 0x01, 0x01, 0xFE, 0x00, 0x00, 0x00, 0x00];

    #[test]
    fn live_dpi_block_parses_and_round_trips() {
        let block = DpiBlock::from_bytes(&LIVE_DPI).expect("parse");
        assert!(!block.angle_snap);
        assert!(block.ripple_control);
        assert_eq!(block.enabled_count(), 6);
        assert_eq!(block.active_stage, 3);
        assert_eq!(block.stages[0].color, [0xFF, 0x00, 0x00]);
        assert_eq!(block.stages[7].color, [0xFF, 0xFF, 0xFF]);
        assert_eq!(block.stage_dpi(1), Some(300));
        assert_eq!(block.to_bytes(), LIVE_DPI);
    }

    #[test]
    fn live_power_block_parses_and_round_trips() {
        let block = PowerBlock::from_bytes(&LIVE_POWER).expect("parse");
        assert_eq!(block.mode, LightMode::BreathingDpi);
        assert_eq!(block.speed, 6);
        assert_eq!(block.brightness, 8);
        assert_eq!(block.color, [0x00, 0xFF, 0x00]);
        assert_eq!(block.sleep_min, 1);
        assert_eq!(block.deep_sleep_min, 10);
        assert_eq!(block.debounce_ms, 4);
        assert_eq!(block.to_bytes().unwrap(), LIVE_POWER);
    }

    #[test]
    fn live_polling_block_is_1000_hz() {
        assert_eq!(
            PollingRate::from_bytes(&LIVE_POLLING).unwrap(),
            PollingRate::Hz1000
        );
        assert_eq!(PollingRate::Hz1000.to_bytes(), LIVE_POLLING);
    }

    #[test]
    fn checksum_matches_live_block() {
        assert!(checksum_ok(&LIVE_DPI, DpiBlock::CHECKSUM_END));
        assert!(checksum_ok(&LIVE_POWER, PowerBlock::CHECKSUM_END));
    }

    #[test]
    fn corrupted_checksum_is_rejected() {
        let mut bad = LIVE_DPI;
        bad[50] ^= 0xFF;
        assert_eq!(
            DpiBlock::from_bytes(&bad).unwrap_err(),
            ReportError::Checksum(0x04)
        );
    }

    #[test]
    fn out_of_range_debounce_is_refused() {
        let mut block = PowerBlock::from_bytes(&LIVE_POWER).unwrap();
        block.debounce_ms = 203;
        assert_eq!(
            block.to_bytes().unwrap_err(),
            ReportError::Range("debounce", 2, 25)
        );
        block.debounce_ms = 25;
        assert!(block.to_bytes().is_ok());
    }

    #[test]
    fn out_of_range_power_fields_are_refused() {
        let base = PowerBlock::from_bytes(&LIVE_POWER).unwrap();
        let mut sleep = base.clone();
        sleep.sleep_min = 174;
        assert_eq!(
            sleep.to_bytes().unwrap_err(),
            ReportError::Range("sleep time", 1, 60)
        );
        let mut speed = base.clone();
        speed.speed = 9;
        assert_eq!(
            speed.to_bytes().unwrap_err(),
            ReportError::Range("speed", 4, 8)
        );
        let mut deep = base;
        deep.deep_sleep_min = 0;
        assert_eq!(
            deep.to_bytes().unwrap_err(),
            ReportError::Range("deep sleep", 1, 60)
        );
    }

    const LIVE_BUTTONS: [u8; 59] = [
        0x08, 0x3B, 0x01, 0x02, 0x00, 0x00, 0x03, 0x00, 0x00, 0x04, 0x00, 0x00, 0x0D, 0x00, 0x00,
        0x3C, 0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0A, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x70,
    ];

    #[test]
    fn live_button_block_round_trips() {
        let block = Buttons::from_bytes(&LIVE_BUTTONS).expect("live");
        assert_eq!(block.entries[0], [0x02, 0x00, 0x00]);
        assert_eq!(block.entries[3], [0x0D, 0x00, 0x00]);
        assert_eq!(block.entries[4], [0x3C, 0x00, 0x00]);
        assert_eq!(block.entries[16], [0x0A, 0x00, 0x00]);
        assert_eq!(block.entries[17], [0x09, 0x00, 0x00]);
        let wire = block.to_bytes();
        assert_eq!(wire[51], 0x09, "slot 17 is written to the 18th position");
        assert_eq!(wire[54], 0x0A, "slot 18 is written to the 17th position");
        assert_eq!(&wire[3..50], &LIVE_BUTTONS[3..50]);
        assert_eq!(Buttons::from_bytes(&wire).unwrap().entries[16], [0x09, 0x00, 0x00]);
    }

    #[test]
    fn buttons_round_trip_and_keep_left_click() {
        let b = Buttons::default_r1();
        assert!(b.has_left_click());
        let raw = b.to_bytes();
        let parsed = Buttons::from_bytes(&raw).unwrap();
        for i in 0..Buttons::MIRROR_FROM {
            assert_eq!(parsed.entries[i], b.entries[i], "slot {}", i + 1);
        }
        assert_eq!(parsed.entries[16], b.entries[17]);
        assert_eq!(parsed.entries[17], b.entries[16]);
        assert!(checksum_ok(&raw, Buttons::CHECKSUM_END));
    }

    #[test]
    fn setting_dpi_updates_high_mask() {
        let mut block = DpiBlock::default_r1();
        block.set_stage_dpi(1, 12_800).unwrap();
        assert_eq!(block.high_mask & 1, 1);
        assert_eq!(block.stage_dpi(1), Some(12_800));
        block.set_stage_dpi(1, 800).unwrap();
        assert_eq!(block.high_mask & 1, 0);
        assert_eq!(block.stage_dpi(1), Some(800));
    }

    #[test]
    fn power_block_rejects_out_of_range() {
        let mut p = PowerBlock::default_r1();
        p.sleep_min = 0;
        assert!(p.to_bytes().is_err());
    }
}
