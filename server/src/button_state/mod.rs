mod system_mute;

use std::{collections::HashMap, sync::Mutex};

use serde::{Deserialize, Serialize};

pub use system_mute::read as read_system_mute;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum StateSource {
    Latch,
    SystemMute,
}

#[derive(Default)]
pub struct Latches(Mutex<HashMap<String, bool>>);

impl Latches {
    pub fn with_initial(initial: HashMap<String, bool>) -> Self {
        Self(Mutex::new(initial))
    }

    pub fn snapshot(&self) -> HashMap<String, bool> {
        self.lock().clone()
    }

    pub fn is_on(&self, button_id: &str) -> bool {
        self.lock().get(button_id).copied().unwrap_or(false)
    }

    pub fn toggle(&self, button_id: &str) {
        let mut latches = self.lock();
        let entry = latches.entry(button_id.to_owned()).or_insert(false);
        *entry = !*entry;
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, bool>> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_flips_state() {
        let latches = Latches::default();
        assert!(!latches.is_on("a"));
        latches.toggle("a");
        assert!(latches.is_on("a"));
        latches.toggle("a");
        assert!(!latches.is_on("a"));
    }
}
