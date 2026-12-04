use serde::{Deserialize, Serialize};

use super::preset::Preset;
use crate::grid_rect::GridRect;

const DEFAULT_FPS: u32 = 15;
const MAX_FPS: u32 = 30;
const DEFAULT_QUALITY: u8 = 92;
const MIN_FPS: u32 = 1;
const MIN_QUALITY: u8 = 1;
const MAX_QUALITY: u8 = 100;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct MirrorConfig {
    pub preset: Preset,
    #[serde(default = "default_hide_on_pc")]
    pub hide_on_pc: bool,
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default = "default_quality")]
    pub quality: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rect: Option<GridRect>,
}

fn default_hide_on_pc() -> bool {
    true
}

fn default_fps() -> u32 {
    DEFAULT_FPS
}

fn default_quality() -> u8 {
    DEFAULT_QUALITY
}

impl MirrorConfig {
    pub fn new(preset: Preset, hide_on_pc: Option<bool>, fps: Option<u32>, quality: Option<u8>) -> Self {
        Self {
            preset,
            hide_on_pc: hide_on_pc.unwrap_or_else(default_hide_on_pc),
            fps: fps.unwrap_or_else(default_fps),
            quality: quality.unwrap_or_else(default_quality),
            rect: None,
        }
    }

    /// Out-of-range settings as (field, message) pairs.
    pub fn problems(&self) -> Vec<(&'static str, String)> {
        let mut found = Vec::new();
        if !(MIN_FPS..=MAX_FPS).contains(&self.fps) {
            found.push(("fps", format!("fps must be between {MIN_FPS} and {MAX_FPS}")));
        }
        if !(MIN_QUALITY..=MAX_QUALITY).contains(&self.quality) {
            found.push(("quality", format!("quality must be between {MIN_QUALITY} and {MAX_QUALITY}")));
        }
        found
    }

    #[cfg(test)]
    pub fn validate(&self) -> anyhow::Result<()> {
        match self.problems().into_iter().next() {
            Some((_, message)) => Err(anyhow::anyhow!(message)),
            None => Ok(()),
        }
    }
}

/// Setting ranges the config editor offers, kept next to the checks that enforce them.
pub const SETTING_RANGES: SettingRanges = SettingRanges {
    fps: (MIN_FPS, MAX_FPS),
    quality: (MIN_QUALITY as u32, MAX_QUALITY as u32),
};

#[derive(Serialize)]
pub struct SettingRanges {
    pub fps: (u32, u32),
    pub quality: (u32, u32),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mirror::preset::METROLIST;

    #[test]
    fn rejects_out_of_range_settings() {
        let config = |fps, quality| MirrorConfig {
            preset: Preset::of(&METROLIST),
            hide_on_pc: true,
            fps,
            quality,
            rect: None,
        };
        assert!(config(15, 85).validate().is_ok());
        assert!(config(0, 85).validate().is_err());
        assert!(config(15, 0).validate().is_err());
    }
}
