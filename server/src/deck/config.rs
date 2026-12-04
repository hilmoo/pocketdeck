use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::{
    button_state::StateSource,
    grid_rect::GridRect,
    mirror::MirrorConfig,
    widgets::WidgetKind,
};

const LEGACY_FREE_COLUMNS: u32 = 24;
const LEGACY_FREE_ROWS: u32 = 12;
const LEGACY_BACK: GridRect = GridRect { x: 0, y: 0, w: 4, h: 2 };

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct DeckConfig {
    #[serde(default)]
    pub server: ServerSettings,
    #[serde(default)]
    pub page: Vec<PageConfig>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct ServerSettings {
    pub bind: IpAddr,
    pub port: u16,
    /// Windows' monitor id of the virtual display to use; unset lets PocketDeck choose.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub virtual_display: Option<u32>,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self { bind: IpAddr::from([0, 0, 0, 0]), port: 8787, virtual_display: None }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct PageConfig {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default = "default_columns")]
    pub columns: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub portrait_columns: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub portrait_rows: Option<u32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub free: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<GridRect>,
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub show_back: bool,
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub back_label: bool,
    /// Read only to upgrade old configs; never written.
    #[serde(default, skip_serializing)]
    pub mirror: Option<MirrorConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub button: Vec<ButtonConfig>,
}

impl DeckConfig {
    pub fn upgrade_legacy_mirrors(&mut self) {
        let mut taken: std::collections::HashSet<String> = self.page.iter().flat_map(|page| page.button.iter().map(|b| b.id.clone())).collect();
        for page in &mut self.page {
            let Some(mirror) = page.mirror.take() else { continue };
            let rect = match (page.free, mirror.rect) {
                (true, Some(rect)) => rect,
                (true, None) => GridRect { x: 0, y: 0, w: page.columns, h: page.rows.unwrap_or(LEGACY_FREE_ROWS) },
                (false, _) => {
                    page.free = true;
                    page.columns = LEGACY_FREE_COLUMNS;
                    page.rows = Some(LEGACY_FREE_ROWS);
                    page.portrait_columns = None;
                    page.portrait_rows = None;
                    GridRect { x: 0, y: 0, w: LEGACY_FREE_COLUMNS, h: LEGACY_FREE_ROWS }
                }
            };
            page.back.get_or_insert(GridRect { w: LEGACY_BACK.w.min(page.columns), ..LEGACY_BACK });
            let base = format!("{}_mirror", page.id);
            let id = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}_{n}") }).find(|id| !taken.contains(id)).unwrap_or(base);
            taken.insert(id.clone());
            page.button.insert(
                0,
                ButtonConfig {
                    id,
                    widget: WidgetKind::mirroring(mirror.preset).unwrap_or_default(),
                    hide_on_pc: Some(mirror.hide_on_pc),
                    fps: Some(mirror.fps),
                    quality: Some(mirror.quality),
                    rect: Some(rect),
                    ..ButtonConfig::default()
                },
            );
        }
    }
}

fn default_true() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

fn default_columns() -> u32 {
    4
}

pub const FONT_SCALE_PERCENT_RANGE: std::ops::RangeInclusive<u32> = 25..=400;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct ButtonConfig {
    pub id: String,
    #[serde(default, skip_serializing_if = "WidgetKind::is_default")]
    pub widget: WidgetKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_scale: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide_on_pc: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<u8>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rect: Option<GridRect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<ActionSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<ActionSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_page: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<StateSource>,
}

impl ButtonConfig {
    /// The capture settings of a mirrored widget; `None` for every other widget.
    pub fn mirror_config(&self) -> Option<MirrorConfig> {
        self.widget.spec().mirrors.map(|preset| MirrorConfig::new(preset, self.hide_on_pc, self.fps, self.quality))
    }

    /// Every action in run order, whether written as `action` or `actions`.
    pub fn all_actions(&self) -> Vec<ActionSpec> {
        self.actions.iter().cloned().chain(self.action.clone()).collect()
    }

    /// Moves a lone `action` into `actions`, so editors only deal with one shape.
    pub fn normalize(&mut self) {
        self.actions = self.all_actions();
        self.action = None;
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ActionSpec {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(flatten)]
    pub params: serde_json::Map<String, serde_json::Value>,
}
