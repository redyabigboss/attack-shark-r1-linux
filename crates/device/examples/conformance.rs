use asr1_device::Device;
use asr1_protocol::{Buttons, DpiBlock, PollingRate, PowerBlock, Report};

fn block(label: &str, raw: &[u8], sum_end: usize) -> bool {
    let sum: u16 = raw[3..sum_end]
        .iter()
        .fold(0u16, |acc, byte| acc.wrapping_add(*byte as u16));
    let ok = raw[sum_end] == (sum >> 8) as u8 && raw[sum_end + 1] == sum as u8;
    println!(
        "  {label:<10} len {:>3}  checksum {}",
        raw.len(),
        if ok { "ok" } else { "BAD" }
    );
    ok
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn main() {
    let dev = Device::open().expect("open the mouse");
    println!("device: {} ({})", dev.path().display(), if dev.is_wired() { "wired" } else { "2.4 GHz" });
    let mut failures = 0u32;

    println!("\n[1] reading the four blocks");
    let dpi_raw = dev.read_block(0x04, 1).expect("read 0x04");
    let power_raw = dev.read_block(0x05, 1).expect("read 0x05");
    let polling_raw = dev.read_block(0x06, 1).expect("read 0x06");
    let buttons_raw = dev.read_block(0x08, 1).expect("read 0x08");
    for (label, raw, end) in [
        ("dpi", &dpi_raw, DpiBlock::CHECKSUM_END),
        ("power", &power_raw, PowerBlock::CHECKSUM_END),
        ("polling", &polling_raw, 0),
        ("buttons", &buttons_raw, Buttons::CHECKSUM_END),
    ] {
        if end == 0 {
            println!("  {label:<10} len {:>3}  checksum n/a", raw.len());
        } else if !block(label, raw, end) {
            failures += 1;
        }
    }

    let dpi = DpiBlock::from_bytes(&dpi_raw).expect("parse 0x04");
    let power = PowerBlock::from_bytes(&power_raw).expect("parse 0x05");
    let polling = PollingRate::from_bytes(&polling_raw).expect("parse 0x06");
    let buttons = Buttons::from_bytes(&buttons_raw).expect("parse 0x08");
    println!("  left click mapped: {}", buttons.has_left_click());
    println!("  polling: {:?}", polling);
    println!("  debounce: {} ms, sleep {} min", power.debounce_ms, power.sleep_min);

    println!("\n[2] dpi stage 1 round trip");
    let mut changed = dpi.clone();
    let original_stage = dpi.stage_dpi(1).expect("stage 1");
    changed.set_stage_dpi(1, 1200).expect("set 1200 dpi");
    match dev.write_report(&Report::Dpi(changed.clone())) {
        Ok(()) => {
            let back = DpiBlock::from_bytes(&dev.read_block(0x04, 1).expect("reread")).expect("parse");
            let ok = back.stage_dpi(1) == Some(1200);
            println!("  wrote 1200 dpi, device holds {:?}: {}", back.stage_dpi(1), if ok { "PASS" } else { "FAIL" });
            if !ok {
                failures += 1;
            }
        }
        Err(e) => {
            println!("  write refused: {e}");
            failures += 1;
        }
    }
    dev.write_report(&Report::Dpi(dpi.clone())).expect("restore dpi");
    let back = DpiBlock::from_bytes(&dev.read_block(0x04, 1).expect("reread")).expect("parse");
    let ok = back.stage_dpi(1) == Some(original_stage);
    println!("  restored {:?}: {}", original_stage, if ok { "PASS" } else { "FAIL" });
    if !ok {
        failures += 1;
    }

    println!("\n[3] polling round trip");
    let target = if polling == PollingRate::Hz1000 {
        PollingRate::Hz500
    } else {
        PollingRate::Hz1000
    };
    match dev.write_report(&Report::Polling(target)) {
        Ok(()) => {
            let back = PollingRate::from_bytes(&dev.read_block(0x06, 1).expect("reread")).expect("parse");
            println!(
                "  wrote {:?}, device holds {:?}: {}",
                target,
                back,
                if back == target { "PASS" } else { "FAIL" }
            );
            if back != target {
                failures += 1;
            }
        }
        Err(e) => {
            println!("  write refused: {e}");
            failures += 1;
        }
    }
    dev.write_report(&Report::Polling(polling)).expect("restore polling");
    let back = PollingRate::from_bytes(&dev.read_block(0x06, 1).expect("reread")).expect("parse");
    println!("  restored {:?}: {}", back, if back == polling { "PASS" } else { "FAIL" });
    if back != polling {
        failures += 1;
    }

    println!("\n[4] debounce round trip");
    let mut changed = power.clone();
    changed.debounce_ms = 8;
    match dev.write_report(&Report::Power(changed)) {
        Ok(()) => {
            let back = PowerBlock::from_bytes(&dev.read_block(0x05, 1).expect("reread")).expect("parse");
            let ok = back.debounce_ms == 8;
            println!("  wrote 8 ms, device holds {} ms: {}", back.debounce_ms, if ok { "PASS" } else { "FAIL" });
            if !ok {
                failures += 1;
            }
        }
        Err(e) => {
            println!("  write refused: {e}");
            failures += 1;
        }
    }
    dev.write_report(&Report::Power(power.clone())).expect("restore power");
    let back = PowerBlock::from_bytes(&dev.read_block(0x05, 1).expect("reread")).expect("parse");
    println!(
        "  restored {} ms: {}",
        back.debounce_ms,
        if back.debounce_ms == power.debounce_ms { "PASS" } else { "FAIL" }
    );
    if back.debounce_ms != power.debounce_ms {
        failures += 1;
    }

    println!("\n[5] button map rewrite (mirror-compensated)");
    match dev.write_report(&Report::Buttons(buttons)) {
        Ok(()) => println!("  identical map accepted after read-back: PASS"),
        Err(e) => {
            println!("  {e}");
            failures += 1;
        }
    }
    let back = Buttons::from_bytes(&dev.read_block(0x08, 1).expect("reread")).expect("parse");
    let ok = back.has_left_click() && back.entries[0][0] == 0x02;
    println!("  left click still slot 1: {}", if ok { "PASS" } else { "FAIL" });
    if !ok {
        failures += 1;
    }

    println!("\n[6] out-of-range writes must be refused");
    let mut bad = power.clone();
    bad.debounce_ms = 203;
    let refused = dev.write_report(&Report::Power(bad)).is_err();
    println!("  debounce 203 ms refused: {}", if refused { "PASS" } else { "FAIL" });
    if !refused {
        failures += 1;
    }

    println!("\nfinal block state");
    let buttons_final = dev.read_block(0x08, 1).expect("read 0x08");
    println!("  buttons: {}", hex(&buttons_final));

    println!("\n{}", if failures == 0 { "ALL CHECKS PASSED" } else { "FAILURES" });
    std::process::exit(if failures == 0 { 0 } else { 1 });
}
