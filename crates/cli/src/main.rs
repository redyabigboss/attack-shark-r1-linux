mod config;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use std::time::Duration;

use asr1_device::Device;
use asr1_protocol::report::{DpiBlock, PowerBlock, Report};
use asr1_protocol::PollingRate;

use crate::config::Config;

#[derive(Parser)]
#[command(name = "asr1", version, about = "Attack Shark R1 Linux configurator")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Status,
    Dpi {
        #[arg(long, value_delimiter = ',')]
        stages: Option<Vec<u16>>,
        #[arg(long)]
        active: Option<u8>,
        #[arg(long, value_delimiter = ',')]
        colors: Option<Vec<String>>,
        #[arg(long)]
        angle_snap: Option<bool>,
        #[arg(long)]
        ripple: Option<bool>,
    },
    Polling {
        hz: u16,
    },
    Power {
        #[arg(long)]
        sleep: Option<u8>,
        #[arg(long)]
        deep_sleep: Option<u8>,
        #[arg(long)]
        debounce: Option<u8>,
    },
    Save,
    Apply,
    Config,
    Update {
        #[arg(long)]
        check: bool,
    },
    Dump {
        id: Option<String>,
        #[arg(long, default_value_t = 64)]
        len: usize,
    },
    Daemon,
    Macro {
        #[command(subcommand)]
        command: MacroCommand,
    },
    Profile {
        #[command(subcommand)]
        command: ProfileCommand,
    },
}

#[derive(Subcommand)]
enum MacroCommand {
    List,
    Play { index: usize },
    Record {
        index: usize,
        #[arg(long, default_value_t = 10)]
        seconds: u64,
    },
    Add { name: String },
    Remove { index: usize },
    Export { path: String },
    Import { path: String },
}

#[derive(Subcommand)]
enum ProfileCommand {
    List,
    Save { name: String },
    Apply { index: usize },
    Delete { index: usize },
    Export { path: String },
    Import { path: String },
}

fn parse_color(text: &str) -> Result<[u8; 3]> {
    let s = text.trim().trim_start_matches('#');
    if s.len() != 6 {
        bail!("colour must be rrggbb, got {text}");
    }
    let r = u8::from_str_radix(&s[0..2], 16)?;
    let g = u8::from_str_radix(&s[2..4], 16)?;
    let b = u8::from_str_radix(&s[4..6], 16)?;
    Ok([r, g, b])
}

fn run_macro(command: MacroCommand) -> Result<()> {
    let mut set = asr1_host::macros::MacroSet::load();
    match command {
        MacroCommand::List => {
            if set.macros.is_empty() {
                println!("no macros");
            }
            for (index, entry) in set.macros.iter().enumerate() {
                println!("{}. {} ({} steps)", index + 1, entry.name, entry.steps.len());
            }
        }
        MacroCommand::Play { index } => {
            let entry = set
                .macros
                .get(index.saturating_sub(1))
                .ok_or_else(|| anyhow::anyhow!("no macro {index}"))?;
            asr1_host::daemon::play("asr1 macro", &entry.steps)
                .map_err(|error| anyhow::anyhow!(error))?;
        }
        MacroCommand::Record { index, seconds } => {
            let position = index.saturating_sub(1);
            if set.macros.get(position).is_none() {
                return Err(anyhow::anyhow!("no macro {index}"));
            }
            println!("recording for {seconds} s; esc stops");
            let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let steps = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            asr1_host::record::record(
                stop,
                std::sync::Arc::clone(&steps),
                std::time::Duration::from_secs(seconds),
            )
            .map_err(|error| anyhow::anyhow!(error))?;
            let captured = steps.lock().map(|buffer| buffer.clone()).unwrap_or_default();
            if captured.is_empty() {
                println!("nothing was recorded");
            } else {
                if let Some(entry) = set.macros.get_mut(position) {
                    entry.steps.extend(captured);
                }
                println!("{}", set.save()?.display());
            }
        }
        MacroCommand::Add { name } => {
            set.insert(&name);
            println!("{}", set.save()?.display());
        }
        MacroCommand::Remove { index } => {
            set.remove(index.saturating_sub(1));
            println!("{}", set.save()?.display());
        }
        MacroCommand::Export { path } => {
            let target = std::path::PathBuf::from(path);
            set.export(&target)?;
            println!("{}", target.display());
        }
        MacroCommand::Import { path } => {
            let source = std::path::PathBuf::from(path);
            let mut incoming = asr1_host::macros::MacroSet::import(&source)?;
            set.macros.append(&mut incoming.macros);
            println!("{}", set.save()?.display());
        }
    }
    Ok(())
}

fn run_profile(command: ProfileCommand) -> Result<()> {
    let mut set = asr1_host::profiles::ProfileSet::load();
    match command {
        ProfileCommand::List => {
            for (index, entry) in set.profiles.iter().enumerate() {
                let mark = if set.active == Some(index) { "*" } else { " " };
                println!("{mark}{}. {}", index + 1, entry.name);
            }
            if set.profiles.is_empty() {
                println!("no profiles");
            }
        }
        ProfileCommand::Save { name } => {
            let device = open()?;
            let profile = asr1_host::profiles::snapshot(&device, &name)
                .map_err(|error| anyhow::anyhow!(error))?;
            let index = set.insert(profile);
            set.active = Some(index - 1);
            println!("{}", set.save()?.display());
        }
        ProfileCommand::Apply { index } => {
            let profile = set
                .profiles
                .get(index.saturating_sub(1))
                .ok_or_else(|| anyhow::anyhow!("no profile {index}"))?
                .clone();
            let device = open()?;
            asr1_host::profiles::apply(&device, &profile)
                .map_err(|error| anyhow::anyhow!(error))?;
            set.active = Some(index - 1);
            let _ = set.save();
            println!("applied {}", profile.name);
        }
        ProfileCommand::Delete { index } => {
            set.remove(index.saturating_sub(1));
            println!("{}", set.save()?.display());
        }
        ProfileCommand::Export { path } => {
            let target = std::path::PathBuf::from(path);
            set.export(&target)?;
            println!("{}", target.display());
        }
        ProfileCommand::Import { path } => {
            let source = std::path::PathBuf::from(path);
            let mut incoming = asr1_host::profiles::ProfileSet::import(&source)?;
            set.profiles.append(&mut incoming.profiles);
            println!("{}", set.save()?.display());
        }
    }
    Ok(())
}

fn parse_id(text: &str) -> Result<u8> {
    let body = text.trim().trim_start_matches("0x");
    u8::from_str_radix(body, 16).with_context(|| format!("report id {text}"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>().join(" ")
}

fn read_any(dev: &Device, id: u8, len: usize) -> Result<Vec<u8>> {
    let request = asr1_protocol::report::ReadRequest::new(id, len as u8, 1).to_bytes();
    dev.set_feature(&request)?;
    std::thread::sleep(Duration::from_millis(if dev.is_wired() { 150 } else { 550 }));
    let probe = dev.get_feature(0xA0, 8)?;
    if probe.get(1) != Some(&1) {
        bail!("no handshake ({})", hex(&probe));
    }
    let block = dev.get_feature(id, len)?;
    if block.first() != Some(&id) {
        bail!("unexpected id ({})", hex(&block));
    }
    Ok(block)
}

fn open() -> Result<Device> {
    let dev = Device::open().context("opening the mouse")?;
    Ok(dev)
}

fn read_state(dev: &Device) -> Result<(DpiBlock, PowerBlock, PollingRate)> {
    let dpi = DpiBlock::from_bytes(&dev.read_block(0x04, 1)?)?;
    let power = PowerBlock::from_bytes(&dev.read_block(0x05, 1)?)?;
    let polling = PollingRate::from_bytes(&dev.read_block(0x06, 1)?)?;
    Ok((dpi, power, polling))
}

fn print_status(dev: &Device) -> Result<()> {
    println!("device: {}", dev.path().display());
    println!("link:   {}", if dev.is_wired() { "wired" } else { "2.4 GHz" });
    match dev.battery(Duration::from_millis(1500)) {
        Ok(Some(level)) => println!("charge: {level}%"),
        Ok(None) => println!("charge: unknown (no heartbeat yet)"),
        Err(e) => println!("charge: unavailable ({e})"),
    }
    let (dpi, power, polling) = read_state(dev)?;
    println!("poll:   {} Hz", polling.hz());
    println!(
        "dpi:    active stage {} = {:?}, {} enabled",
        dpi.active_stage,
        dpi.active_dpi(),
        dpi.enabled_count()
    );
    for i in 1..=8u8 {
        let stage = &dpi.stages[i as usize - 1];
        println!(
            "  {i}: {:>6} dpi  colour #{:02x}{:02x}{:02x}  {}",
            dpi.stage_dpi(i).unwrap_or(0),
            stage.color[0],
            stage.color[1],
            stage.color[2],
            if stage.enabled { "on" } else { "off" }
        );
    }
    println!(
        "sensor: angle snap {}  ripple {}",
        dpi.angle_snap, dpi.ripple_control
    );
    println!(
        "power:  sleep {} min  deep {} min  debounce {} ms",
        power.sleep_min, power.deep_sleep_min, power.debounce_ms
    );
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Status => {
            let dev = open()?;
            print_status(&dev)?;
        }
        Command::Dpi {
            stages,
            active,
            colors,
            angle_snap,
            ripple,
        } => {
            let dev = open()?;
            let mut block = DpiBlock::from_bytes(&dev.read_block(0x04, 1)?)?;
            if let Some(values) = stages {
                if values.len() > 8 {
                    bail!("at most 8 stages");
                }
                for (i, dpi) in values.iter().enumerate() {
                    block.set_stage_dpi(i as u8 + 1, *dpi)?;
                    block.stages[i].enabled = true;
                }
                for stage in block.stages.iter_mut().skip(values.len()) {
                    stage.enabled = false;
                }
            }
            if let Some(values) = colors {
                for (i, text) in values.iter().enumerate().take(8) {
                    block.stages[i].color = parse_color(text)?;
                }
            }
            if let Some(stage) = active {
                if !(1..=8).contains(&stage) {
                    bail!("active stage must be 1..=8");
                }
                block.active_stage = stage;
            }
            if let Some(v) = angle_snap {
                block.angle_snap = v;
            }
            if let Some(v) = ripple {
                block.ripple_control = v;
            }
            dev.write_report(&Report::Dpi(block))?;
            println!("dpi block written");
        }
        Command::Polling { hz } => {
            let rate = PollingRate::from_hz(hz).with_context(|| format!("unsupported rate {hz}"))?;
            let dev = open()?;
            dev.write_report(&Report::Polling(rate))?;
            println!("polling set to {hz} Hz");
        }
        Command::Power {
            sleep,
            deep_sleep,
            debounce,
        } => {
            let dev = open()?;
            let mut block = PowerBlock::from_bytes(&dev.read_block(0x05, 1)?)?;
            if let Some(v) = sleep {
                block.sleep_min = v;
            }
            if let Some(v) = deep_sleep {
                block.deep_sleep_min = v;
            }
            if let Some(v) = debounce {
                block.debounce_ms = v;
            }
            dev.write_report(&Report::Power(block))?;
            println!("power block written");
        }
        Command::Save => {
            let dev = open()?;
            let (dpi, power, polling) = read_state(&dev)?;
            let cfg = Config::from_device(&dpi, &power, polling);
            let path = config::save(&cfg)?;
            println!("saved to {}", path.display());
        }
        Command::Config => {
            match config::load()? {
                Some(cfg) => println!("{}", serde_json::to_string_pretty(&cfg)?),
                None => println!("{}", serde_json::to_string_pretty(&Config::default())?),
            }
        }
        Command::Apply => {
            let cfg = config::load()?.context("no saved config")?;
            let dev = open()?;
            let dpi = cfg.dpi_block()?;
            dev.write_report(&Report::Dpi(dpi))?;
            let base = PowerBlock::from_bytes(&dev.read_block(0x05, 1)?)?;
            dev.write_report(&Report::Power(cfg.power_block(&base)))?;
            let rate =
                PollingRate::from_hz(cfg.polling_hz).context("unsupported polling rate")?;
            dev.write_report(&Report::Polling(rate))?;
            println!("config applied");
        }
        Command::Dump { id, len } => {
            let dev = open()?;
            let ids: Vec<u8> = match id.as_deref() {
                Some(text) => vec![parse_id(text)?],
                None => (0x04..=0x24).collect(),
            };
            for block in ids {
                match read_any(&dev, block, len) {
                    Ok(bytes) => println!("{block:02x}  {}", hex(&bytes)),
                    Err(error) => println!("{block:02x}  {error}"),
                }
            }
        }
        Command::Daemon => {
            println!("watching the mouse buttons");
            let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let notice = std::sync::Arc::new(std::sync::Mutex::new(None));
            let signal = std::sync::Arc::clone(&notice);
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(asr1_host::daemon::run_reporting(stop, signal));
            });
            std::thread::sleep(std::time::Duration::from_millis(400));
            let text = notice.lock().ok().and_then(|slot| slot.clone());
            if let Some(text) = text {
                eprintln!("{text}");
            }
            match rx.recv() {
                Ok(Ok(())) => {}
                Ok(Err(error)) => return Err(anyhow::anyhow!(error)),
                Err(_) => {}
            }
        }
        Command::Macro { command } => run_macro(command)?,
        Command::Profile { command } => run_profile(command)?,
        Command::Update { check } => match asr1_update::check()? {
            Some(release) => {
                println!("current {}", asr1_update::VERSION);
                println!("latest  {}", release.version);
                if !check {
                    let staged = asr1_update::stage(&release)?;
                    let path = asr1_update::replace(&staged)?;
                    println!("updated {}", path.display());
                }
            }
            None => println!("up to date ({})", asr1_update::VERSION),
        },
    }
    Ok(())
}
