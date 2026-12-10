use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use attackshark_protocol::report::{DpiBlock, PowerBlock};
use attackshark_protocol::PollingRate;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub polling_hz: u16,
    pub active_stage: u8,
    pub angle_snap: bool,
    pub ripple_control: bool,
    pub stages: Vec<StageConfig>,
    pub sleep_min: u8,
    pub deep_sleep_min: u8,
    pub debounce_ms: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageConfig {
    pub dpi: u16,
    pub enabled: bool,
    pub color: [u8; 3],
}

impl Default for Config {
    fn default() -> Self {
        let block = DpiBlock::default_r1();
        let stages = block
            .stages
            .iter()
            .enumerate()
            .map(|(i, s)| StageConfig {
                dpi: block.stage_dpi(i as u8 + 1).unwrap_or(800),
                enabled: s.enabled,
                color: s.color,
            })
            .collect();
        let power = PowerBlock::default_r1();
        Self {
            polling_hz: 1000,
            active_stage: 1,
            angle_snap: false,
            ripple_control: true,
            stages,
            sleep_min: power.sleep_min,
            deep_sleep_min: power.deep_sleep_min,
            debounce_ms: power.debounce_ms,
        }
    }
}

impl Config {
    pub fn from_device(dpi: &DpiBlock, power: &PowerBlock, polling: PollingRate) -> Self {
        let stages = (1..=8)
            .map(|i| StageConfig {
                dpi: dpi.stage_dpi(i).unwrap_or(0),
                enabled: dpi.stages[i as usize - 1].enabled,
                color: dpi.stages[i as usize - 1].color,
            })
            .collect();
        Self {
            polling_hz: polling.hz(),
            active_stage: dpi.active_stage,
            angle_snap: dpi.angle_snap,
            ripple_control: dpi.ripple_control,
            stages,
            sleep_min: power.sleep_min,
            deep_sleep_min: power.deep_sleep_min,
            debounce_ms: power.debounce_ms,
        }
    }

    pub fn dpi_block(&self) -> Result<DpiBlock> {
        let mut block = DpiBlock::default_r1();
        block.angle_snap = self.angle_snap;
        block.ripple_control = self.ripple_control;
        block.active_stage = self.active_stage;
        for (i, stage) in self.stages.iter().take(8).enumerate() {
            block.stages[i].enabled = stage.enabled;
            block.stages[i].color = stage.color;
            block.set_stage_dpi(i as u8 + 1, stage.dpi)?;
        }
        Ok(block)
    }

    pub fn power_block(&self, base: &PowerBlock) -> PowerBlock {
        PowerBlock {
            mode: base.mode,
            speed: base.speed,
            brightness: base.brightness,
            color: base.color,
            sleep_min: self.sleep_min,
            deep_sleep_min: self.deep_sleep_min,
            debounce_ms: self.debounce_ms,
        }
    }
}

pub fn config_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join("attackshark-r1.json");
            if dir.join("portable").exists() || candidate.exists() {
                return candidate;
            }
        }
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("attackshark-r1").join("config.json")
}

pub fn load() -> Result<Option<Config>> {
    let path = config_path();
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path)?;
    Ok(Some(serde_json::from_str(&text)?))
}

pub fn save(config: &Config) -> Result<PathBuf> {
    let path = config_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, serde_json::to_string_pretty(config)?)?;
    Ok(path)
}
