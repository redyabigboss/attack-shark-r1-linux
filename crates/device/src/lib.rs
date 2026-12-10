use std::fs::{File, OpenOptions};
use std::io;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

use asr1_protocol::{report_len, Event, MODEL_ID_R1, PID_RECEIVER, PID_WIRED, VENDOR_ID};

#[derive(Debug, thiserror::Error)]
pub enum DeviceError {
    #[error("mouse not found (VID {VENDOR_ID:04x}, PID {PID_RECEIVER:04x}/{PID_WIRED:04x})")]
    NotFound,
    #[error("no permission to open {path}: install the udev rule and replug the mouse")]
    Permission { path: PathBuf },
    #[error("the mouse did not answer the read handshake for report {0:#04x}")]
    NoAnswer(u8),
    #[error("unexpected report length {got} for id {id:#04x} (expected {expected})")]
    Length {
        id: u8,
        expected: usize,
        got: usize,
    },
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    #[error("protocol error: {0}")]
    Protocol(#[from] asr1_protocol::ReportError),
    #[error("report {id:#04x} did not stick: wrote {expected}, device holds {got}")]
    Verify {
        id: u8,
        expected: String,
        got: String,
    },
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn matches_written(id: u8, written: &[u8], readback: &[u8]) -> bool {
    if written.len() != readback.len() {
        return false;
    }
    if id != 0x08 {
        return written == readback;
    }
    if written[..51] != readback[..51] {
        return false;
    }
    let left = [written[51], written[52], written[53], written[54], written[55], written[56]];
    let right = [readback[51], readback[52], readback[53], readback[54], readback[55], readback[56]];
    (left == right) || (left[..3] == right[3..] && left[3..] == right[..3])
}

fn ioc(nr: libc::c_ulong, size: usize) -> libc::c_ulong {
    (3 << 30) | ((size as libc::c_ulong) << 16) | ((b'H' as libc::c_ulong) << 8) | nr
}

fn ioctl_sfeature(fd: i32, buf: &mut [u8]) -> io::Result<()> {
    let req = ioc(0x06, buf.len());
    let rc = unsafe { libc::ioctl(fd, req, buf.as_mut_ptr()) };
    if rc < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn ioctl_gfeature(fd: i32, buf: &mut [u8]) -> io::Result<()> {
    let req = ioc(0x07, buf.len());
    let rc = unsafe { libc::ioctl(fd, req, buf.as_mut_ptr()) };
    if rc < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn hidid(path: &Path) -> Option<(u16, u16)> {
    let text = std::fs::read_to_string(path.join("device/uevent")).ok()?;
    let line = text.lines().find(|l| l.starts_with("HID_ID="))?;
    let mut parts = line.split('=').nth(1)?.split(':');
    parts.next()?;
    let vid = u16::from_str_radix(parts.next()?, 16).ok()?;
    let pid = u16::from_str_radix(parts.next()?, 16).ok()?;
    Some((vid, pid))
}

pub fn candidates() -> Vec<PathBuf> {
    candidates_with_pid().into_iter().map(|(p, _)| p).collect()
}

fn candidates_with_pid() -> Vec<(PathBuf, u16)> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/class/hidraw") else {
        return out;
    };
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let sys = Path::new("/sys/class/hidraw").join(&name);
        if let Some((vid, pid)) = hidid(&sys) {
            if vid == VENDOR_ID && (pid == PID_RECEIVER || pid == PID_WIRED) {
                out.push((PathBuf::from("/dev").join(name), pid));
            }
        }
    }
    out.sort();
    out
}

pub struct Device {
    file: File,
    path: PathBuf,
    wired: bool,
}

impl Device {
    pub fn open() -> Result<Self, DeviceError> {
        let mut denied: Option<PathBuf> = None;
        for (path, pid) in candidates_with_pid() {
            match OpenOptions::new().read(true).write(true).open(&path) {
                Ok(file) => {
                    let dev = Self {
                        file,
                        path,
                        wired: pid == PID_WIRED,
                    };
                    if dev.is_vendor_collection() {
                        return Ok(dev);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => denied = Some(path),
                Err(e) => return Err(DeviceError::Io(e)),
            }
        }
        match denied {
            Some(path) => Err(DeviceError::Permission { path }),
            None => Err(DeviceError::NotFound),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_wired(&self) -> bool {
        self.wired
    }

    fn is_vendor_collection(&self) -> bool {
        let descriptor = Path::new("/sys/class/hidraw")
            .join(self.path.file_name().unwrap_or_default())
            .join("device/report_descriptor");
        let Ok(bytes) = std::fs::read(&descriptor) else {
            return false;
        };
        let has_usage_page = bytes
            .windows(2)
            .any(|w| w[0] == 0x05 && w[1] == 0x0B);
        let has_dpi_report = bytes
            .windows(2)
            .any(|w| w[0] == 0x85 && w[1] == 0x04);
        has_usage_page && has_dpi_report
    }

    pub fn get_feature(&self, id: u8, len: usize) -> Result<Vec<u8>, DeviceError> {
        let mut buf = vec![0u8; len];
        buf[0] = id;
        ioctl_gfeature(self.file.as_raw_fd(), &mut buf)?;
        Ok(buf)
    }

    fn set_feature(&self, buf: &[u8]) -> Result<(), DeviceError> {
        let mut owned = buf.to_vec();
        ioctl_sfeature(self.file.as_raw_fd(), &mut owned)?;
        Ok(())
    }

    pub fn read_raw_block(&self, id: u8, len: usize, flag: u8) -> Result<Vec<u8>, DeviceError> {
        let pause = if self.wired {
            Duration::from_millis(150)
        } else {
            Duration::from_millis(550)
        };
        let request = asr1_protocol::report::ReadRequest::new(id, len as u8, flag).to_bytes();
        let mut last = DeviceError::NoAnswer(id);
        for attempt in 0..4 {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(150));
            }
            self.set_feature(&request)?;
            std::thread::sleep(pause + Duration::from_millis(150 * attempt));
            let probe = match self.get_feature(0xA0, 8) {
                Ok(probe) => probe,
                Err(e) => {
                    last = e;
                    continue;
                }
            };
            if probe.get(1) != Some(&0x01) {
                last = DeviceError::NoAnswer(id);
                continue;
            }
            let buf = self.get_feature(id, len)?;
            if buf.len() != len || buf[0] != id {
                last = DeviceError::Length {
                    id,
                    expected: len,
                    got: buf.len(),
                };
                continue;
            }
            return Ok(buf);
        }
        Err(last)
    }

    pub fn read_block(&self, id: u8, flag: u8) -> Result<Vec<u8>, DeviceError> {
        let len = report_len(id).ok_or(DeviceError::NoAnswer(id))?;
        self.read_raw_block(id, len, flag)
    }

    pub fn wait_event(&self, timeout: Duration) -> Result<Option<Event>, DeviceError> {
        let fd = self.file.as_raw_fd();
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
        let rc = unsafe { libc::poll(&mut pfd, 1, ms) };
        if rc < 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted {
                return Ok(None);
            }
            return Err(DeviceError::Io(err));
        }
        if rc == 0 {
            return Ok(None);
        }
        let mut buf = [0u8; 64];
        let read = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
        if read < 0 {
            return Err(DeviceError::Io(io::Error::last_os_error()));
        }
        Ok(Event::parse(&buf[..read as usize]))
    }

    pub fn battery(&self, timeout: Duration) -> Result<Option<u8>, DeviceError> {
        let deadline = std::time::Instant::now() + timeout;
        while std::time::Instant::now() < deadline {
            if let Some(ev) = self.wait_event(Duration::from_millis(250))? {
                if ev.model == MODEL_ID_R1 {
                    if let Some(level) = ev.battery() {
                        return Ok(Some(level));
                    }
                }
            }
        }
        Ok(None)
    }

    pub fn write_report(&self, report: &asr1_protocol::Report) -> Result<(), DeviceError> {
        let bytes = report.to_vec()?;
        let id = report.id();
        self.set_feature(&bytes)?;
        std::thread::sleep(if self.wired {
            Duration::from_millis(150)
        } else {
            Duration::from_millis(600)
        });
        let mut last = DeviceError::NoAnswer(id);
        for _ in 0..3 {
            let readback = match self.read_block(id, 1) {
                Ok(readback) => readback,
                Err(e) => {
                    last = e;
                    continue;
                }
            };
            if matches_written(id, &bytes, &readback) {
                return Ok(());
            }
            last = DeviceError::Verify {
                id,
                expected: hex(&bytes),
                got: hex(&readback),
            };
        }
        Err(last)
    }
}

#[cfg(test)]
mod tests {
    use super::matches_written;
    use asr1_protocol::Buttons;

    fn mirror_swapped(bytes: &[u8]) -> Vec<u8> {
        let mut out = bytes.to_vec();
        out[51..54].copy_from_slice(&bytes[54..57]);
        out[54..57].copy_from_slice(&bytes[51..54]);
        out
    }

    #[test]
    fn exact_match_holds_for_plain_blocks() {
        let bytes = [0x06u8, 0x09, 0x01, 0x01, 0xfe, 0, 0, 0, 0];
        assert!(matches_written(0x06, &bytes, &bytes));
        let mut other = bytes;
        other[3] = 0x02;
        assert!(!matches_written(0x06, &bytes, &other));
    }

    #[test]
    fn button_block_tolerates_the_slot_mirror() {
        let bytes = Buttons::default_r1().to_bytes();
        assert!(matches_written(0x08, &bytes, &bytes));
        assert!(matches_written(0x08, &bytes, &mirror_swapped(&bytes)));
        let mut broken = bytes;
        broken[3] = 0x01;
        assert!(!matches_written(0x08, &bytes, &broken));
        assert!(!matches_written(0x08, &bytes, &bytes[..58]));
    }

    #[test]
    fn button_block_rejects_a_zeroed_map() {
        let bytes = Buttons::default_r1().to_bytes();
        let empty = vec![0u8; bytes.len()];
        assert!(!matches_written(0x08, &bytes, &empty));
    }
}
