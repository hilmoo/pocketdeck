mod metrolist;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::window::WindowMatch;

pub use metrolist::SPEC as METROLIST;

const PRESETS: &[&PresetSpec] = &[&METROLIST];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MediaCommand {
    PlayPause,
    Next,
    Previous,
    SeekTo(f64),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TapCommand {
    Media(MediaCommand),
    SetSlider(WheelSlider),
}

/// A slider of the mirrored window that is set by scrolling, because it ignores posted clicks and drags.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct WheelSlider {
    /// Where to scroll, as fractions of the window width and height.
    pub x: f64,
    pub y: f64,
    pub steps: u16,
    /// From 0.0 (empty) to 1.0 (full).
    pub level: f64,
}

/// A tappable area of the mirrored window, as fractions of its width and height.
pub struct Region {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
    /// Receives the horizontal tap position as a fraction of the window width.
    pub command: fn(f64) -> TapCommand,
}

pub struct PresetSpec {
    pub name: &'static str,
    pub window: WindowMatch,
    pub media_app_id: &'static str,
    pub aspect_ratio: f64,
    pub regions: &'static [Region],
}

#[derive(Clone, Copy)]
pub struct Preset(&'static PresetSpec);

impl std::fmt::Debug for Preset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Preset({})", self.0.name)
    }
}

impl PartialEq for Preset {
    fn eq(&self, other: &Self) -> bool {
        self.0.name == other.0.name
    }
}

impl Eq for Preset {}

impl Preset {
    pub const fn of(spec: &'static PresetSpec) -> Self {
        Self(spec)
    }

    pub fn all() -> impl Iterator<Item = Preset> {
        PRESETS.iter().map(|spec| Preset(spec))
    }

    pub fn named(name: &str) -> Option<Preset> {
        Self::all().find(|preset| preset.0.name == name)
    }

    pub fn name(self) -> &'static str {
        self.0.name
    }

    pub fn window(self) -> WindowMatch {
        self.0.window
    }

    pub fn media_app_id(self) -> &'static str {
        self.0.media_app_id
    }

    pub fn aspect_ratio(self) -> f64 {
        self.0.aspect_ratio
    }

    pub fn command_at(self, x: f64, y: f64) -> Option<TapCommand> {
        self.0
            .regions
            .iter()
            .find(|r| (r.left..=r.right).contains(&x) && (r.top..=r.bottom).contains(&y))
            .map(|r| (r.command)(x))
    }
}

impl Serialize for Preset {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0.name)
    }
}

impl<'de> Deserialize<'de> for Preset {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Preset::named(&name).ok_or_else(|| {
            let known: Vec<_> = Preset::all().map(Preset::name).collect();
            serde::de::Error::custom(format!("unknown preset {name:?}; known presets: {}", known.join(", ")))
        })
    }
}
