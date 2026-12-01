use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::{button_state::StateSource, grid_rect::GridRect, mirror::MirrorConfig};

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
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self { bind: IpAddr::from([0, 0, 0, 0]), port: 8787 }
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mirror: Option<MirrorConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub button: Vec<ButtonConfig>,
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

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct ButtonConfig {
    pub id: String,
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
