use anyhow::ensure;
use serde::Serialize;

use super::config::{ButtonConfig, PageConfig};
use crate::{grid_rect::GridRect, icon_library};

const DEFAULT_PORTRAIT_COLUMNS: u32 = 3;
const DEFAULT_BACK_WIDTH: u32 = 3;

#[derive(Clone, Serialize)]
pub struct PhoneLayout {
    pub home: String,
    pub pages: Vec<PhonePage>,
}

#[derive(Clone, Serialize)]
pub struct PhonePage {
    pub id: String,
    pub title: String,
    pub hidden: bool,
    pub columns: u32,
    pub rows: u32,
    pub portrait_columns: u32,
    pub portrait_rows: u32,
    pub free: bool,
    pub back: Option<GridRect>,
    pub show_back: bool,
    pub back_label: bool,
    pub buttons: Vec<PhoneButton>,
    pub mirror: Option<PhoneMirror>,
}

#[derive(Clone, Serialize)]
pub struct PhoneMirror {
    pub widget: &'static str,
    pub source: String,
    pub aspect: f64,
    pub rect: Option<GridRect>,
}

#[derive(Clone, Serialize)]
pub struct PhoneButton {
    pub widget: &'static str,
    pub id: String,
    pub format: Option<&'static str>,
    pub font_scale: Option<u32>,
    pub label: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub opens_page: Option<String>,
    pub stateful: bool,
    pub rect: Option<GridRect>,
}

impl PhoneButton {
    pub fn from_config(button: &ButtonConfig) -> anyhow::Result<Self> {
        if let Some(color) = &button.color {
            ensure!(is_hex_color(color), "color {color:?} must look like #rgb or #rrggbb");
        }
        Ok(Self {
            widget: button.widget.name(),
            id: button.id.clone(),
            format: chosen_format(button),
            font_scale: button.font_scale,
            label: button.label.clone(),
            icon: icon_name(button)?,
            color: button.color.clone(),
            opens_page: button.open_page.clone(),
            stateful: button.state.is_some(),
            rect: button.rect,
        })
    }
}

impl PhonePage {
    pub fn from_config(page: &PageConfig, buttons: Vec<PhoneButton>) -> anyhow::Result<Self> {
        let portrait_columns = if page.free {
            page.columns
        } else {
            page.portrait_columns.unwrap_or_else(|| page.columns.min(DEFAULT_PORTRAIT_COLUMNS))
        };
        for (name, value) in [
            ("columns", Some(page.columns)),
            ("rows", page.rows),
            ("portrait_columns", Some(portrait_columns)),
            ("portrait_rows", page.portrait_rows),
        ] {
            ensure!(value != Some(0), "{name} must be at least 1");
        }
        let count = buttons.len() as u32;
        Ok(Self {
            id: page.id.clone(),
            title: if page.title.is_empty() { page.id.clone() } else { page.title.clone() },
            hidden: page.hidden,
            columns: page.columns,
            rows: page.rows.unwrap_or_else(|| rows_needed(count, page.columns)),
            portrait_columns,
            portrait_rows: if page.free {
                page.rows.unwrap_or(1)
            } else {
                page.portrait_rows.unwrap_or_else(|| rows_needed(count, portrait_columns))
            },
            free: page.free,
            back: page.free.then(|| page.back.unwrap_or(GridRect { x: 0, y: 0, w: page.columns.min(DEFAULT_BACK_WIDTH), h: 1 })),
            show_back: page.show_back,
            back_label: page.back_label,
            buttons,
            mirror: page.mirror.as_ref().map(|mirror| PhoneMirror {
                widget: "mirror-video",
                source: page.id.clone(),
                aspect: mirror.preset.aspect_ratio(),
                rect: mirror.rect,
            }),
        })
    }
}

fn chosen_format(button: &ButtonConfig) -> Option<&'static str> {
    let formats = button.widget.formats();
    let wanted = button.format.as_deref();
    formats.iter().copied().find(|format| Some(*format) == wanted).or(formats.first().copied())
}

fn icon_name(button: &ButtonConfig) -> anyhow::Result<Option<String>> {
    let Some(name) = button.icon.as_deref().filter(|name| !name.is_empty()) else {
        return Ok(None);
    };
    icon_library::check(name)?;
    Ok(Some(name.to_owned()))
}

fn rows_needed(button_count: u32, columns: u32) -> u32 {
    button_count.div_ceil(columns).max(1)
}

pub(super) fn is_hex_color(text: &str) -> bool {
    let digits = text.strip_prefix('#').unwrap_or("");
    matches!(digits.len(), 3 | 6) && digits.chars().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::{super::config::WidgetKind, *};

    #[test]
    fn icons_must_be_lucide_names() {
        let button = |icon: &str| ButtonConfig {
            id: "a".into(),
            widget: WidgetKind::Button,
            format: None,
            font_scale: None,
            label: String::new(),
            icon: Some(icon.into()),
            color: None,
            action: None,
            actions: vec![],
            open_page: None,
            state: None,
            rect: None,
        };
        assert_eq!(icon_name(&button("volume-x")).unwrap(), Some("volume-x".into()));
        assert_eq!(icon_name(&button("")).unwrap(), None);
        assert!(icon_name(&button("🔇")).is_err());
        assert!(icon_name(&button("mute.png")).is_err());
    }

    #[test]
    fn widgets_resolve_their_default_format() {
        let widget = |kind, format: Option<&str>| ButtonConfig {
            id: "w".into(),
            widget: kind,
            format: format.map(str::to_owned),
            font_scale: None,
            label: String::new(),
            icon: None,
            color: None,
            rect: None,
            action: None,
            actions: vec![],
            open_page: None,
            state: None,
        };
        assert_eq!(chosen_format(&widget(WidgetKind::Clock, None)), Some("24h"));
        assert_eq!(chosen_format(&widget(WidgetKind::Clock, Some("12h"))), Some("12h"));
        assert_eq!(chosen_format(&widget(WidgetKind::Date, None)), Some("long"));
        assert_eq!(chosen_format(&widget(WidgetKind::Button, None)), None);
    }

    #[test]
    fn validates_hex_colors() {
        assert!(is_hex_color("#fff"));
        assert!(is_hex_color("#1a2B3c"));
        assert!(!is_hex_color("red"));
        assert!(!is_hex_color("#12345"));
    }

    #[test]
    fn rows_round_up() {
        assert_eq!(rows_needed(5, 4), 2);
        assert_eq!(rows_needed(0, 4), 1);
    }
}
