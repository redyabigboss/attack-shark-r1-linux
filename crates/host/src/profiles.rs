use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use asr1_device::Device;
use asr1_protocol::report::{Buttons, DpiBlock, PowerBlock, Report};
use asr1_protocol::PollingRate;

use crate::paths;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub dpi: Vec<u8>,
    pub power: Vec<u8>,
    pub polling: Vec<u8>,
    pub buttons: Vec<u8>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ProfileSet {
    pub profiles: Vec<Profile>,
    pub active: Option<usize>,
}

pub fn path() -> PathBuf {
    paths::config_dir().join("profiles.json")
}

impl ProfileSet {
    pub fn load() -> Self {
        std::fs::read_to_string(path())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<PathBuf> {
        let target = path();
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&target, serde_json::to_string_pretty(self)?)?;
        Ok(target)
    }

    pub fn insert(&mut self, profile: Profile) -> usize {
        self.profiles.push(profile);
        self.profiles.len()
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.profiles.len() {
            self.profiles.remove(index);
            self.active = self.active.filter(|current| *current < self.profiles.len());
        }
    }

    pub fn rename(&mut self, index: usize, name: &str) {
        if let Some(entry) = self.profiles.get_mut(index) {
            entry.name = name.to_string();
        }
    }

    pub fn export(&self, target: &PathBuf) -> std::io::Result<()> {
        std::fs::write(target, serde_json::to_string_pretty(self)?)
    }

    pub fn import(source: &PathBuf) -> std::io::Result<Self> {
        let text = std::fs::read_to_string(source)?;
        Ok(serde_json::from_str(&text)?)
    }
}

pub fn snapshot(device: &Device, name: &str) -> Result<Profile, String> {
    let dpi = device.read_block(0x04, 1).map_err(|e| e.to_string())?;
    let power = device.read_block(0x05, 1).map_err(|e| e.to_string())?;
    let polling = device.read_block(0x06, 1).map_err(|e| e.to_string())?;
    let buttons = device.read_block(0x08, 1).map_err(|e| e.to_string())?;
    Ok(Profile {
        name: name.to_string(),
        dpi,
        power,
        polling,
        buttons,
    })
}

pub fn apply(device: &Device, profile: &Profile) -> Result<(), String> {
    let dpi = DpiBlock::from_bytes(&profile.dpi).map_err(|e| e.to_string())?;
    device
        .write_report(&Report::Dpi(dpi))
        .map_err(|e| e.to_string())?;
    std::thread::sleep(std::time::Duration::from_millis(120));
    let power = PowerBlock::from_bytes(&profile.power).map_err(|e| e.to_string())?;
    device
        .write_report(&Report::Power(power))
        .map_err(|e| e.to_string())?;
    std::thread::sleep(std::time::Duration::from_millis(120));
    let polling = PollingRate::from_bytes(&profile.polling).map_err(|e| e.to_string())?;
    device
        .write_report(&Report::Polling(polling))
        .map_err(|e| e.to_string())?;
    std::thread::sleep(std::time::Duration::from_millis(120));
    let buttons = Buttons::from_bytes(&profile.buttons).map_err(|e| e.to_string())?;
    device
        .write_report(&Report::Buttons(buttons))
        .map_err(|e| e.to_string())?;
    Ok(())
}
