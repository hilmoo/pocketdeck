use serde::{Deserialize, Serialize};

use super::window::WindowMatch;
use crate::grid_rect::GridRect;

const DEFAULT_FPS: u32 = 15;
const MAX_FPS: u32 = 30;
const DEFAULT_QUALITY: u8 = 92;
const MIN_RENDER_SCALE: f32 = 1.0;
const MAX_RENDER_SCALE: f32 = 4.0;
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
    pub render_scale: Option<f32>,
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
    /// Out-of-range settings as (field, message) pairs.
    pub fn problems(&self) -> Vec<(&'static str, String)> {
        let mut found = Vec::new();
        if !(MIN_FPS..=MAX_FPS).contains(&self.fps) {
            found.push(("fps", format!("fps must be between {MIN_FPS} and {MAX_FPS}")));
        }
        if !(MIN_QUALITY..=MAX_QUALITY).contains(&self.quality) {
            found.push(("quality", format!("quality must be between {MIN_QUALITY} and {MAX_QUALITY}")));
        }
        if let Some(scale) = self.render_scale {
            if !(MIN_RENDER_SCALE..=MAX_RENDER_SCALE).contains(&scale) {
                found.push(("render_scale", format!("render_scale must be between {MIN_RENDER_SCALE:.1} and {MAX_RENDER_SCALE:.1}")));
            }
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
    render_scale: (MIN_RENDER_SCALE, MAX_RENDER_SCALE),
};

#[derive(Serialize)]
pub struct SettingRanges {
    pub fps: (u32, u32),
    pub quality: (u32, u32),
    pub render_scale: (f32, f32),
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    Metrolist,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MediaCommand {
    PlayPause,
    Next,
    Previous,
    SeekTo(f64),
}

struct Region {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    command: fn(f64) -> MediaCommand,
}

const METROLIST_PROGRESS_LEFT: f64 = 0.057;
const METROLIST_PROGRESS_RIGHT: f64 = 0.943;

const METROLIST_REGIONS: [Region; 4] = [
    Region { left: 0.27, right: 0.375, top: 0.24, bottom: 0.46, command: |_| MediaCommand::Previous },
    Region { left: 0.375, right: 0.62, top: 0.24, bottom: 0.46, command: |_| MediaCommand::PlayPause },
    Region { left: 0.625, right: 0.73, top: 0.24, bottom: 0.46, command: |_| MediaCommand::Next },
    Region {
        left: METROLIST_PROGRESS_LEFT,
        right: METROLIST_PROGRESS_RIGHT,
        top: 0.78,
        bottom: 0.92,
        command: |x| {
            MediaCommand::SeekTo((x - METROLIST_PROGRESS_LEFT) / (METROLIST_PROGRESS_RIGHT - METROLIST_PROGRESS_LEFT))
        },
    },
];

impl Preset {
    pub const ALL: [Preset; 1] = [Preset::Metrolist];

    pub fn window(self) -> WindowMatch {
        match self {
            Preset::Metrolist => WindowMatch { title: "Miniplayer", class: "SunAwtFrame", process_file: "metrolist.exe" },
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Preset::Metrolist => "Metrolist miniplayer",
        }
    }

    pub fn media_app_id(self) -> &'static str {
        match self {
            Preset::Metrolist => "Metrolist.Desktop",
        }
    }

    pub fn aspect_ratio(self) -> f64 {
        match self {
            Preset::Metrolist => 420.0 / 240.0,
        }
    }

    pub fn command_at(self, x: f64, y: f64) -> Option<MediaCommand> {
        let regions = match self {
            Preset::Metrolist => &METROLIST_REGIONS,
        };
        regions
            .iter()
            .find(|r| (r.left..=r.right).contains(&x) && (r.top..=r.bottom).contains(&y))
            .map(|r| (r.command)(x))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_taps_to_metrolist_controls() {
        let at = |x, y| Preset::Metrolist.command_at(x, y);
        assert_eq!(at(0.5, 0.35), Some(MediaCommand::PlayPause));
        assert_eq!(at(0.32, 0.35), Some(MediaCommand::Previous));
        assert_eq!(at(0.68, 0.35), Some(MediaCommand::Next));
        assert_eq!(at(0.5, 0.05), None);
    }

    #[test]
    fn progress_taps_become_fractions() {
        let Some(MediaCommand::SeekTo(start)) = Preset::Metrolist.command_at(0.057, 0.85) else { panic!() };
        let Some(MediaCommand::SeekTo(middle)) = Preset::Metrolist.command_at(0.5, 0.85) else { panic!() };
        assert!(start.abs() < 1e-9);
        assert!((middle - 0.5).abs() < 0.01);
    }

    #[test]
    fn rejects_out_of_range_settings() {
        let config = |fps, quality, render_scale| MirrorConfig {
            preset: Preset::Metrolist,
            hide_on_pc: true,
            fps,
            quality,
            render_scale,
            rect: None,
        };
        assert!(config(15, 85, None).validate().is_ok());
        assert!(config(15, 85, Some(2.0)).validate().is_ok());
        assert!(config(0, 85, None).validate().is_err());
        assert!(config(15, 0, None).validate().is_err());
        assert!(config(15, 85, Some(0.5)).validate().is_err());
        assert!(config(15, 85, Some(9.0)).validate().is_err());
    }
}
