use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use asr1_host::daemon;
use asr1_host::evdev;
use asr1_host::macros::Step;

const NAME: &str = "asr1 test macro";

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
fn playback_emits_keyboard_events() {
    if !uinput_ready() {
        return;
    }
    let watcher = std::thread::spawn(|| {
        let start = Instant::now();
        let node = loop {
            if let Some(node) = find_node() {
                break node;
            }
            if start.elapsed() > Duration::from_secs(3) {
                return Vec::new();
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let mut reader = loop {
            match evdev::Reader::open(&node) {
                Ok(reader) => break reader,
                Err(_) if start.elapsed() < Duration::from_secs(3) => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => return Vec::new(),
            }
        };
        let mut seen = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            match evdev::wait(std::slice::from_mut(&mut reader), 100) {
                Ok(Some((_, event))) => seen.push((event.kind, event.code, event.value)),
                Ok(None) => {}
                Err(_) => break,
            }
            if seen.len() >= 4 {
                break;
            }
        }
        seen
    });

    std::thread::sleep(Duration::from_millis(120));
    let steps = vec![
        Step::Key {
            usage: 0x04,
            down: true,
        },
        Step::Delay { ms: 250 },
        Step::Key {
            usage: 0x04,
            down: false,
        },
    ];
    let result = daemon::play(NAME, &steps);
    let seen = watcher.join().expect("watcher");
    assert!(result.is_ok(), "play failed: {result:?}");
    let down = seen
        .iter()
        .any(|(kind, code, value)| *kind == 1 && *code == 30 && *value == 1);
    let up = seen
        .iter()
        .any(|(kind, code, value)| *kind == 1 && *code == 30 && *value == 0);
    eprintln!("captured: {seen:?}");
    assert!(!seen.is_empty(), "the macro device produced no events");
    assert!(down, "no key down event: {seen:?}");
    assert!(up, "no key up event: {seen:?}");
}

#[test]
fn playback_of_delays_only_returns_quickly() {
    let started = Instant::now();
    let result = daemon::play(NAME, &[Step::Delay { ms: 30 }]);
    assert!(result.is_ok());
    assert!(started.elapsed() < Duration::from_secs(2));
}
