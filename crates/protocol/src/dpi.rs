include!("dpi_table.rs.inc");

pub const LOW_RANGE_MAX: u16 = 10_000;
pub const HIGH_RANGE_MIN: u16 = 10_100;
pub const MIN_DPI: u16 = 100;
pub const MAX_DPI: u16 = 18_000;
pub const DPI_STEP: u16 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DpiError {
    #[error("DPI {0} is outside {MIN_DPI}..={MAX_DPI}")]
    OutOfRange(u16),
    #[error("DPI {0} is not a multiple of {DPI_STEP}")]
    NotOnStep(u16),
}

pub fn encode_dpi(dpi: u16) -> Result<(u8, bool), DpiError> {
    if !(MIN_DPI..=MAX_DPI).contains(&dpi) {
        return Err(DpiError::OutOfRange(dpi));
    }
    if !dpi.is_multiple_of(DPI_STEP) {
        return Err(DpiError::NotOnStep(dpi));
    }
    DPI_CODES
        .iter()
        .find(|(d, _)| *d == dpi)
        .map(|(_, c)| (*c, dpi >= HIGH_RANGE_MIN))
        .ok_or(DpiError::OutOfRange(dpi))
}

pub fn decode_dpi(code: u8, high_range: bool) -> Option<u16> {
    DPI_CODES
        .iter()
        .find(|(d, c)| *c == code && ((*d >= HIGH_RANGE_MIN) == high_range))
        .map(|(d, _)| *d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_round_trips_every_entry() {
        for (dpi, code) in DPI_CODES {
            let (c, high) = encode_dpi(*dpi).expect("must encode");
            assert_eq!(c, *code, "code for {dpi}");
            assert_eq!(decode_dpi(c, high), Some(*dpi), "decode {dpi}");
        }
    }

    #[test]
    fn live_codes_decode() {
        assert_eq!(decode_dpi(0x06, false), Some(300));
        assert_eq!(decode_dpi(0x12, false), Some(800));
        assert_eq!(decode_dpi(0x01, false), None);
    }

    #[test]
    fn rejects_bad_values() {
        assert_eq!(encode_dpi(50).unwrap_err(), DpiError::OutOfRange(50));
        assert_eq!(encode_dpi(18_100).unwrap_err(), DpiError::OutOfRange(18_100));
        assert_eq!(encode_dpi(850).unwrap_err(), DpiError::NotOnStep(850));
    }
}
