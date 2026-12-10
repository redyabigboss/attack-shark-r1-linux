use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use asr1_device::Device;
use asr1_protocol::report::Buttons;

use crate::evdev;
use crate::keymap;
use crate::macros::{MacroSet, Step};
use crate::uinput;

pub const ACTION_MACRO: u8 = 0x12;

const FORWARDED: [u16; 7] = [
    evdev::BTN_LEFT,
    evdev::BTN_RIGHT,
    evdev::BTN_MIDDLE,
    evdev::BTN_SIDE,
    evdev::BTN_EXTRA,
    evdev::BTN_FORWARD,
    evdev::BTN_BACK,
];

pub fn keys_for(steps: &[Step]) -> Vec<u16> {
    let mut codes = Vec::new();
    for step in steps {
        let code = match step {
            Step::Key { usage, .. } => keymap::linux_key(*usage),
            Step::Button { code, .. } => keymap::linux_button(*code),
            Step::Delay { .. } => None,
        };
        if let Some(code) = code {
            if !codes.contains(&code) {
                codes.push(code);
            }
        }
    }
    codes
}

pub fn play(node: &str, steps: &[Step]) -> Result<(), String> {
    let keys = keys_for(steps);
    if keys.is_empty() {
        let total: u32 = steps
            .iter()
            .map(|step| match step {
                Step::Delay { ms } => *ms,
                _ => 0,
            })
            .sum();
        std::thread::sleep(Duration::from_millis(total.min(60_000) as u64));
        return Ok(());
    }
    let mut device =
        uinput::Device::create(node, &keys).map_err(|error| format!("/dev/uinput: {error}"))?;
    std::thread::sleep(Duration::from_millis(80));
    for step in steps {
        match step {
            Step::Key { usage, down } => {
                if let Some(code) = keymap::linux_key(*usage) {
                    device.key(code, *down).map_err(|error| error.to_string())?;
                    device.sync().map_err(|error| error.to_string())?;
                }
            }
            Step::Button { code, down } => {
                if let Some(code) = keymap::linux_button(*code) {
                    device.key(code, *down).map_err(|error| error.to_string())?;
                    device.sync().map_err(|error| error.to_string())?;
                }
            }
            Step::Delay { ms } => {
                let ms = (*ms).min(60_000) as u64;
                std::thread::sleep(Duration::from_millis(ms));
            }
        }
    }
    for code in keys {
        let _ = device.key(code, false);
    }
    let _ = device.sync();
    Ok(())
}

pub fn slot_for(code: u16) -> Option<usize> {
    match code {
        evdev::BTN_LEFT => Some(0),
        evdev::BTN_RIGHT => Some(1),
        evdev::BTN_MIDDLE => Some(2),
        evdev::BTN_EXTRA | evdev::BTN_FORWARD => Some(6),
        evdev::BTN_SIDE | evdev::BTN_BACK => Some(7),
        _ => None,
    }
}

pub fn read_buttons() -> Option<Buttons> {
    let device = Device::open().ok()?;
    let bytes = device.read_block(0x08, 1).ok()?;
    Buttons::from_bytes(&bytes).ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Forward,
    Swallow,
    Trigger(usize),
}

pub fn decision(buttons: Option<&Buttons>, code: u16, value: i32) -> Decision {
    let Some(block) = buttons else {
        return Decision::Forward;
    };
    let Some(index) = macro_index(block, code) else {
        return Decision::Forward;
    };
    if value == 1 {
        Decision::Trigger(index)
    } else {
        Decision::Swallow
    }
}

fn macro_index(buttons: &Buttons, code: u16) -> Option<usize> {
    let slot = slot_for(code)?;
    let entry = buttons.entries[slot];
    if entry[0] != ACTION_MACRO {
        return None;
    }
    let index = entry[2] as usize;
    if index == 0 {
        None
    } else {
        Some(index - 1)
    }
}

pub fn run() -> Result<(), String> {
    run_until(Arc::new(AtomicBool::new(false)))
}

pub fn run_until(stop: Arc<AtomicBool>) -> Result<(), String> {
    run_reporting(stop, Arc::new(Mutex::new(None)))
}

pub fn run_reporting(stop: Arc<AtomicBool>, notice: Arc<Mutex<Option<String>>>) -> Result<(), String> {
    let nodes = evdev::pointer_nodes();
    if nodes.is_empty() {
        return Err("the mouse event node was not found".into());
    }
    let mut readers = Vec::new();
    for node in &nodes {
        let reader = evdev::Reader::open(node)
            .map_err(|error| format!("{}: {error}", node.display()))?;
        readers.push(reader);
    }
    let macros = MacroSet::load();
    let mut keys: Vec<u16> = FORWARDED.to_vec();
    for entry in &macros.macros {
        for code in keys_for(&entry.steps) {
            if !keys.contains(&code) {
                keys.push(code);
            }
        }
    }
    let mut sink = uinput::Device::create("Attack Shark R1 Linux", &keys)
        .map_err(|error| format!("/dev/uinput: {error}"))?;
    std::thread::sleep(Duration::from_millis(80));
    let mut grabbed = true;
    for reader in readers.iter_mut() {
        if reader.grab(true).is_err() {
            grabbed = false;
        }
    }
    if !grabbed {
        for reader in readers.iter_mut() {
            let _ = reader.grab(false);
        }
        if let Ok(mut slot) = notice.lock() {
            *slot = Some("input is busy: buttons cannot be captured".to_string());
        }
    }
    let mut buttons = read_buttons();
    let mut stamp = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        if stamp.elapsed() >= Duration::from_millis(1500) {
            buttons = read_buttons();
            stamp = Instant::now();
        }
        let Some((_, event)) = evdev::wait(&mut readers, 200).map_err(|e| e.to_string())? else {
            continue;
        };
        match event.kind {
            evdev::EV_SYN => {
                if grabbed {
                    let _ = sink.sync();
                }
            }
            evdev::EV_REL => {
                if grabbed {
                    let _ = sink.rel(event.code, event.value);
                }
            }
            evdev::EV_KEY => match decision(buttons.as_ref(), event.code, event.value) {
                Decision::Forward => {
                    if grabbed {
                        let _ = sink.key(event.code, event.value != 0);
                    }
                }
                Decision::Swallow => {}
                Decision::Trigger(index) => {
                    if let Some(entry) = macros.macros.get(index) {
                        let steps = entry.steps.clone();
                        let name = entry.name.clone();
                        std::thread::spawn(move || {
                            let _ = play(&format!("asr1 {name}"), &steps);
                        });
                    }
                }
            },
            _ => {}
        }
    }
    for reader in readers.iter_mut() {
        let _ = reader.grab(false);
    }
    Ok(())
}
