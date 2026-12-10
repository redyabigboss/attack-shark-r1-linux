use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::keymap;
use crate::paths;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    Key { usage: u16, down: bool },
    Button { code: u16, down: bool },
    Delay { ms: u32 },
}

impl Step {
    pub fn label(&self) -> String {
        match self {
            Self::Key { usage, down } => {
                let name = keymap::key_label(*usage).unwrap_or("key");
                if *down {
                    format!("{name} down")
                } else {
                    format!("{name} up")
                }
            }
            Self::Button { code, down } => {
                let name = keymap::BUTTONS
                    .iter()
                    .find(|(hid, _, _)| hid == code)
                    .map(|(_, _, label)| *label)
                    .unwrap_or("mouse");
                if *down {
                    format!("{name} down")
                } else {
                    format!("{name} up")
                }
            }
            Self::Delay { ms } => format!("{ms} ms"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Macro {
    pub name: String,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MacroSet {
    pub macros: Vec<Macro>,
}

pub fn path() -> PathBuf {
    paths::config_dir().join("macros.json")
}

impl MacroSet {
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

    pub fn get(&self, index: usize) -> Option<&Macro> {
        self.macros.get(index)
    }

    pub fn insert(&mut self, name: &str) -> usize {
        self.macros.push(Macro {
            name: name.to_string(),
            steps: Vec::new(),
        });
        self.macros.len()
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.macros.len() {
            self.macros.remove(index);
        }
    }

    pub fn rename(&mut self, index: usize, name: &str) {
        if let Some(entry) = self.macros.get_mut(index) {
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
