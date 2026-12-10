use crate::MODEL_ID_R1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Battery(u8),
    Ack(u8),
    Unknown { kind: u8, value: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub model: u8,
    pub kind: EventKind,
}

impl Event {
    pub const LEN: usize = 5;
    pub const PREFIX: u8 = 0x03;

    pub fn looks_like_event(buf: &[u8]) -> bool {
        buf.len() >= Self::LEN && buf[0] == Self::PREFIX
    }

    pub fn parse(buf: &[u8]) -> Option<Self> {
        if !Self::looks_like_event(buf) {
            return None;
        }
        let kind = match buf[2] {
            0x40 => EventKind::Battery(buf[4].saturating_mul(10).min(100)),
            0x50 => EventKind::Ack(buf[3]),
            other => EventKind::Unknown {
                kind: other,
                value: buf[4],
            },
        };
        Some(Self {
            model: buf[1],
            kind,
        })
    }

    pub fn is_r1(&self) -> bool {
        self.model == MODEL_ID_R1
    }

    pub fn battery(&self) -> Option<u8> {
        match self.kind {
            EventKind::Battery(level) => Some(level),
            _ => None,
        }
    }

    pub fn is_ok_ack(&self) -> bool {
        matches!(self.kind, EventKind::Ack(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE_BATTERY: [u8; 5] = [0x03, 0x10, 0x40, 0x01, 0x08];

    #[test]
    fn live_battery_frame_decodes() {
        let ev = Event::parse(&LIVE_BATTERY).expect("parse");
        assert!(ev.is_r1());
        assert_eq!(ev.battery(), Some(80));
    }

    #[test]
    fn ack_decodes() {
        let ev = Event::parse(&[0x03, 0x10, 0x50, 0x00, 0x00]).unwrap();
        assert!(ev.is_ok_ack());
        assert_eq!(ev.battery(), None);
    }

    #[test]
    fn foreign_frame_is_rejected() {
        assert!(Event::parse(&[0x00, 0x10, 0x40, 0x01, 0x08]).is_none());
        assert!(Event::parse(&[0x03, 0x10]).is_none());
    }

    #[test]
    fn battery_is_capped() {
        let ev = Event::parse(&[0x03, 0x10, 0x40, 0x01, 0xFF]).unwrap();
        assert_eq!(ev.battery(), Some(100));
    }
}
