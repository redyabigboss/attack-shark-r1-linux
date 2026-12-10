pub mod dpi;
pub mod event;
pub mod report;

pub use dpi::{decode_dpi, encode_dpi, DpiError};
pub use event::{Event, EventKind};
pub use report::{Buttons, DpiBlock, PollingRate, PowerBlock, ReadRequest, Report, ReportError};

pub const VENDOR_ID: u16 = 0x1D57;
pub const PID_RECEIVER: u16 = 0xFA60;
pub const PID_WIRED: u16 = 0xFA61;
pub const MODEL_ID_R1: u8 = 0x10;

pub const REPORT_LENGTHS: &[(u8, usize)] = &[
    (0x04, 56),
    (0x05, 15),
    (0x06, 9),
    (0x07, 8),
    (0x08, 59),
    (0x09, 64),
    (0x0A, 8),
    (0x0B, 8),
    (0x0C, 10),
    (0x10, 8),
    (0xA0, 8),
    (0x22, 134),
    (0x23, 134),
    (0x24, 8),
    (0x25, 15),
    (0x26, 9),
    (0x27, 8),
    (0x28, 133),
    (0x29, 64),
    (0x2A, 133),
    (0x2B, 8),
    (0x2C, 10),
    (0x2D, 133),
    (0x2E, 7),
];

pub fn report_len(id: u8) -> Option<usize> {
    REPORT_LENGTHS
        .iter()
        .find(|(rid, _)| *rid == id)
        .map(|(_, len)| *len)
}

pub fn checksum_into(buf: &mut [u8], end: usize) {
    let sum: u16 = buf[3..end]
        .iter()
        .fold(0u16, |acc, b| acc.wrapping_add(*b as u16));
    buf[end] = (sum >> 8) as u8;
    buf[end + 1] = sum as u8;
}

pub fn checksum_ok(buf: &[u8], end: usize) -> bool {
    if buf.len() < end + 2 {
        return false;
    }
    let sum: u16 = buf[3..end]
        .iter()
        .fold(0u16, |acc, b| acc.wrapping_add(*b as u16));
    buf[end] == (sum >> 8) as u8 && buf[end + 1] == sum as u8
}
