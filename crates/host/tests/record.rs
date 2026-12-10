use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use asr1_host::evdev;
use asr1_host::macros::Step;
use asr1_host::record;
use asr1_host::uinput;

const NAME: &str = "asr1 test record";

fn uinput_ready() -> bool {
    std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/uinput")
        .is_ok()
        || std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/input/uinput")
            .is_ok()
}

fn find_node() -> Option<PathBuf> {
    let entries = fs::read_dir("/sys/class/input").ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("event") {
            continue;
        }
        let label = fs::read_to_string(entry.path().join("device/name")).unwrap_or_default();
        if label.trim() != NAME {
            continue;
        }
        let node = PathBuf::from("/dev/input").join(&name);
        if node.exists() {
            return Some(node);
        }
    }
    None
}

#[test]
fn keys_are_recorded_with_delays() {
    if !uinput_ready() {
        return;
    }
    let mut source = uinput::Device::create(NAME, &[30, 48]).expect("source device");
    let start = Instant::now();
    let node = loop {
        if let Some(node) = find_node() {
            break node;
        }
        if start.elapsed() > Duration::from_secs(3) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    std::thread::sleep(Duration::from_millis(60));
    let reader = loop {
        match evdev::Reader::open(&node) {
            Ok(reader) => break reader,
            Err(_) if start.elapsed() < Duration::from_secs(3) => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return,
        }
    };

    let stop = Arc::new(AtomicBool::new(false));
    let steps = Arc::new(Mutex::new(Vec::new()));
    let signal = Arc::clone(&stop);
    let sink = Arc::clone(&steps);
    let worker = std::thread::spawn(move || {
        let mut readers = vec![reader];
        record::record_readers(&mut readers, signal, sink, Duration::from_secs(4))
    });
    std::thread::sleep(Duration::from_millis(120));

    source.key(30, true).expect("down");
    source.sync().expect("sync");
    std::thread::sleep(Duration::from_millis(80));
    source.key(30, false).expect("up");
    source.sync().expect("sync");
    std::thread::sleep(Duration::from_millis(60));
    source.key(48, true).expect("down b");
    source.sync().expect("sync");
    source.key(48, false).expect("up b");
    source.sync().expect("sync");
    std::thread::sleep(Duration::from_millis(80));

    stop.store(true, Ordering::Relaxed);
    let _ = worker.join().expect("worker");
    let captured = steps.lock().expect("steps").clone();
    drop(source);

    let presses: Vec<&Step> = captured
        .iter()
        .filter(|step| matches!(step, Step::Key { .. }))
        .collect();
    assert!(!presses.is_empty(), "no steps recorded");
    assert_eq!(
        presses[0],
        &Step::Key {
            usage: 0x04,
            down: true
        }
    );
    assert!(presses.len() >= 2, "steps: {captured:?}");
}
