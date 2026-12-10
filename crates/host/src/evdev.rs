use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::io::AsRawFd;
use std::path::PathBuf;

pub const VENDOR: u16 = 0x1D57;

pub const BTN_LEFT: u16 = 0x110;
pub const BTN_RIGHT: u16 = 0x111;
pub const BTN_MIDDLE: u16 = 0x112;
pub const BTN_SIDE: u16 = 0x113;
pub const BTN_EXTRA: u16 = 0x114;
pub const BTN_FORWARD: u16 = 0x115;
pub const BTN_BACK: u16 = 0x116;

pub const EV_SYN: u16 = 0;
pub const EV_KEY: u16 = 1;
pub const EV_REL: u16 = 2;

const REL_X_BIT: u16 = 0;
const REL_Y_BIT: u16 = 1;
const POLLIN: libc::c_short = 0x0001;

#[repr(C)]
#[derive(Clone, Copy)]
struct InputEvent {
    sec: libc::c_long,
    usec: libc::c_long,
    kind: u16,
    code: u16,
    value: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub kind: u16,
    pub code: u16,
    pub value: i32,
}

pub fn keyboard_nodes() -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir("/sys/class/input") else {
        return Vec::new();
    };
    let mut nodes = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("event") {
            continue;
        }
        let key = fs::read_to_string(entry.path().join("device/capabilities/key"))
            .unwrap_or_default();
        if !has_bit(&key, 30) {
            continue;
        }
        let node = PathBuf::from("/dev/input").join(&name);
        if node.exists() {
            nodes.push(node);
        }
    }
    nodes.sort();
    nodes
}

pub fn pointer_nodes() -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir("/sys/class/input") else {
        return Vec::new();
    };
    let mut nodes = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("event") {
            continue;
        }
        let base = entry.path().join("device");
        let vendor = fs::read_to_string(base.join("id/vendor")).unwrap_or_default();
        if u16::from_str_radix(vendor.trim(), 16).ok() != Some(VENDOR) {
            continue;
        }
        let rel = fs::read_to_string(base.join("capabilities/rel")).unwrap_or_default();
        let key = fs::read_to_string(base.join("capabilities/key")).unwrap_or_default();
        if !has_bit(&rel, REL_X_BIT) || !has_bit(&rel, REL_Y_BIT) {
            continue;
        }
        if !has_bit(&key, BTN_LEFT) {
            continue;
        }
        let node = PathBuf::from("/dev/input").join(&name);
        if node.exists() {
            nodes.push(node);
        }
    }
    nodes.sort();
    nodes
}

pub(crate) fn has_bit(text: &str, bit: u16) -> bool {
    let mut words: Vec<u64> = Vec::new();
    for word in text.split_whitespace() {
        match u64::from_str_radix(word, 16) {
            Ok(value) => words.push(value),
            Err(_) => return false,
        }
    }
    words.reverse();
    match words.get(bit as usize / 64) {
        Some(value) => value & (1 << (bit % 64)) != 0,
        None => false,
    }
}

pub struct Reader {
    file: File,
    grabbed: bool,
}

impl Reader {
    pub fn open(path: &PathBuf) -> io::Result<Self> {
        let file = File::open(path)?;
        Ok(Self {
            file,
            grabbed: false,
        })
    }

    pub fn grab(&mut self, enable: bool) -> io::Result<()> {
        const EVIOCGRAB: libc::c_ulong = 0x4004_4590;
        let value = if enable { 1 as libc::c_ulong } else { 0 };
        let result = unsafe { libc::ioctl(self.file.as_raw_fd(), EVIOCGRAB, value) };
        if result < 0 {
            return Err(io::Error::last_os_error());
        }
        self.grabbed = enable;
        Ok(())
    }

    fn read_event(&mut self) -> io::Result<Event> {
        let mut buffer = [0u8; std::mem::size_of::<InputEvent>()];
        self.file.read_exact(&mut buffer)?;
        let event = unsafe { std::ptr::read_unaligned(buffer.as_ptr() as *const InputEvent) };
        Ok(Event {
            kind: event.kind,
            code: event.code,
            value: event.value,
        })
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        if self.grabbed {
            let _ = self.grab(false);
        }
    }
}

pub fn wait(readers: &mut [Reader], timeout_ms: i32) -> io::Result<Option<(usize, Event)>> {
    let mut fds: Vec<libc::pollfd> = readers
        .iter()
        .map(|reader| libc::pollfd {
            fd: reader.file.as_raw_fd(),
            events: POLLIN,
            revents: 0,
        })
        .collect();
    let ready = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout_ms) };
    if ready < 0 {
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::Interrupted {
            return Ok(None);
        }
        return Err(error);
    }
    if ready == 0 {
        return Ok(None);
    }
    for (index, fd) in fds.iter().enumerate() {
        if fd.revents & POLLIN != 0 {
            let event = readers[index].read_event()?;
            return Ok(Some((index, event)));
        }
    }
    Ok(None)
}
