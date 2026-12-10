use std::ffi::CString;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::io::AsRawFd;
use std::path::Path;

use crate::evdev;

const UI_DEV_CREATE: libc::c_ulong = 0x5501;
const UI_DEV_DESTROY: libc::c_ulong = 0x5502;
const UI_DEV_SETUP: libc::c_ulong = 0x405C_5503;
const UI_SET_EVBIT: libc::c_ulong = 0x4004_5564;
const UI_SET_KEYBIT: libc::c_ulong = 0x4004_5565;
const UI_SET_RELBIT: libc::c_ulong = 0x4004_5566;

const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_HWHEEL: u16 = 6;
const REL_WHEEL: u16 = 8;
const REL_WHEEL_HI_RES: u16 = 0x0B;
const REL_HWHEEL_HI_RES: u16 = 0x0C;
const SYN_REPORT: u16 = 0;

#[repr(C)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

#[repr(C)]
struct UinputSetup {
    id: InputId,
    name: [u8; 80],
    ff_effects_max: u32,
}

#[repr(C)]
struct InputEvent {
    sec: libc::c_long,
    usec: libc::c_long,
    kind: u16,
    code: u16,
    value: i32,
}

pub struct Device {
    file: File,
}

fn ioctl(fd: libc::c_int, request: libc::c_ulong, value: libc::c_ulong) -> io::Result<()> {
    let result = unsafe { libc::ioctl(fd, request, value) };
    if result < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

impl Device {
    pub fn create(name: &str, keys: &[u16]) -> io::Result<Self> {
        let file = OpenOptions::new()
            .write(true)
            .open(Path::new("/dev/uinput"))
            .or_else(|_| OpenOptions::new().write(true).open(Path::new("/dev/input/uinput")))?;
        let fd = file.as_raw_fd();
        ioctl(fd, UI_SET_EVBIT, evdev::EV_KEY as libc::c_ulong)?;
        ioctl(fd, UI_SET_EVBIT, evdev::EV_REL as libc::c_ulong)?;
        ioctl(fd, UI_SET_EVBIT, evdev::EV_SYN as libc::c_ulong)?;
        for axis in [
            REL_X,
            REL_Y,
            REL_HWHEEL,
            REL_WHEEL,
            REL_WHEEL_HI_RES,
            REL_HWHEEL_HI_RES,
        ] {
            ioctl(fd, UI_SET_RELBIT, axis as libc::c_ulong)?;
        }
        for code in keys {
            ioctl(fd, UI_SET_KEYBIT, *code as libc::c_ulong)?;
        }
        let mut setup = UinputSetup {
            id: InputId {
                bustype: 0x03,
                vendor: 0x1D57,
                product: 0xFA60,
                version: 1,
            },
            name: [0; 80],
            ff_effects_max: 0,
        };
        let label = CString::new(name.replace('\0', ""))
            .unwrap_or_else(|_| CString::new("asr1").unwrap_or_default());
        let bytes = label.as_bytes_with_nul();
        let take = bytes.len().min(setup.name.len());
        setup.name[..take].copy_from_slice(&bytes[..take]);
        let result = unsafe {
            libc::ioctl(
                fd,
                UI_DEV_SETUP,
                &setup as *const UinputSetup as libc::c_ulong,
            )
        };
        if result < 0 {
            return Err(io::Error::last_os_error());
        }
        ioctl(fd, UI_DEV_CREATE, 0)?;
        Ok(Self { file })
    }

    pub fn key(&mut self, code: u16, down: bool) -> io::Result<()> {
        self.push(evdev::EV_KEY, code, if down { 1 } else { 0 })
    }

    pub fn rel(&mut self, axis: u16, value: i32) -> io::Result<()> {
        self.push(evdev::EV_REL, axis, value)
    }

    pub fn sync(&mut self) -> io::Result<()> {
        self.push(evdev::EV_SYN, SYN_REPORT, 0)
    }

    pub fn push(&mut self, kind: u16, code: u16, value: i32) -> io::Result<()> {
        let event = InputEvent {
            sec: 0,
            usec: 0,
            kind,
            code,
            value,
        };
        let bytes = unsafe {
            std::slice::from_raw_parts(
                &event as *const InputEvent as *const u8,
                std::mem::size_of::<InputEvent>(),
            )
        };
        self.file.write_all(bytes)?;
        self.file.flush()
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = ioctl(self.file.as_raw_fd(), UI_DEV_DESTROY, 0);
    }
}
