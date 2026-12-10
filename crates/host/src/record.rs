use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::evdev;
use crate::keymap;
use crate::macros::Step;

const GAP_MS: u32 = 20;
const KEY_ESC: u16 = 1;

pub fn record_readers(
    readers: &mut [evdev::Reader],
    stop: Arc<AtomicBool>,
    steps: Arc<Mutex<Vec<Step>>>,
    limit: Duration,
) -> Result<(), String> {
    let start = Instant::now();
    let mut last = start;
    while !stop.load(Ordering::Relaxed) && start.elapsed() < limit {
        let Some((_, event)) = evdev::wait(readers, 100).map_err(|error| error.to_string())? else {
            continue;
        };
        if event.kind != evdev::EV_KEY {
            continue;
        }
        if event.code == KEY_ESC && event.value == 1 {
            break;
        }
        let Some(usage) = keymap::hid_usage(event.code) else {
            continue;
        };
        let gap = last.elapsed().as_millis() as u32;
        let mut buffer = steps.lock().map_err(|_| "step buffer is poisoned")?;
        if gap >= GAP_MS {
            buffer.push(Step::Delay {
                ms: gap.min(60_000),
            });
        }
        buffer.push(Step::Key {
            usage,
            down: event.value == 1,
        });
        drop(buffer);
        last = Instant::now();
    }
    Ok(())
}

pub fn record(
    stop: Arc<AtomicBool>,
    steps: Arc<Mutex<Vec<Step>>>,
    limit: Duration,
) -> Result<(), String> {
    let nodes = evdev::keyboard_nodes();
    if nodes.is_empty() {
        return Err("no keyboard event node was found".into());
    }
    let mut readers = Vec::new();
    for node in &nodes {
        if let Ok(reader) = evdev::Reader::open(node) {
            readers.push(reader);
        }
    }
    if readers.is_empty() {
        return Err("nothing to record from: keyboards are not readable".into());
    }
    for reader in readers.iter_mut() {
        let _ = reader.grab(true);
    }
    let result = record_readers(&mut readers, stop, steps, limit);
    for reader in readers.iter_mut() {
        let _ = reader.grab(false);
    }
    result
}
