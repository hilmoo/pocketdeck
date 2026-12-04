mod button;
mod clock;
mod date;
mod metrolist;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::mirror::Preset;

const WIDGETS: &[&WidgetSpec] = &[&button::SPEC, &clock::SPEC, &date::SPEC, &metrolist::SPEC];
const DEFAULT_WIDGET: &str = "button";

pub struct WidgetSpec {
    pub name: &'static str,
    pub interactive: bool,
    /// The `format` values the widget understands; the first is the default. Empty when it has no formats.
    pub formats: &'static [&'static str],
    pub text_scale: bool,
    pub mirrors: Option<Preset>,
}

#[derive(Clone, Copy)]
pub struct WidgetKind(&'static WidgetSpec);

impl std::fmt::Debug for WidgetKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WidgetKind({})", self.0.name)
    }
}

impl PartialEq for WidgetKind {
    fn eq(&self, other: &Self) -> bool {
        self.0.name == other.0.name
    }
}

impl Eq for WidgetKind {}

impl Default for WidgetKind {
    fn default() -> Self {
        Self::named(DEFAULT_WIDGET).expect("the default widget is registered")
    }
}

impl WidgetKind {
    pub fn all() -> impl Iterator<Item = WidgetKind> {
        WIDGETS.iter().map(|spec| WidgetKind(spec))
    }

    pub fn named(name: &str) -> Option<WidgetKind> {
        Self::all().find(|kind| kind.0.name == name)
    }

    pub fn mirroring(preset: Preset) -> Option<WidgetKind> {
        Self::all().find(|kind| kind.0.mirrors == Some(preset))
    }

    pub fn spec(self) -> &'static WidgetSpec {
        self.0
    }

    pub fn name(self) -> &'static str {
        self.0.name
    }

    pub fn formats(self) -> &'static [&'static str] {
        self.0.formats
    }

    /// Whether the widget is the default, which the config leaves implicit.
    pub fn is_default(&self) -> bool {
        self.0.name == DEFAULT_WIDGET
    }
}

impl Serialize for WidgetKind {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0.name)
    }
}

impl<'de> Deserialize<'de> for WidgetKind {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        WidgetKind::named(&name).ok_or_else(|| {
            let known: Vec<_> = WidgetKind::all().map(WidgetKind::name).collect();
            serde::de::Error::custom(format!("unknown widget {name:?}; known widgets: {}", known.join(", ")))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_names_are_unique() {
        let mut names: Vec<_> = WidgetKind::all().map(WidgetKind::name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), WIDGETS.len());
    }

    #[test]
    fn every_preset_has_a_widget() {
        for preset in Preset::all() {
            assert!(WidgetKind::mirroring(preset).is_some(), "no widget shows the {} preset", preset.name());
        }
    }
}
