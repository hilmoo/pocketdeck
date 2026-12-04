mod actions;
mod config;
mod layout;
mod validation;

use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use anyhow::{anyhow, bail, Context};

use crate::button_state::{self, Latches, StateSource};
use actions::ActionRegistry;
use config::ButtonConfig;
use crate::mirror::MirrorConfig;

pub use actions::{key_names as hotkey_key_names, modifier_names as hotkey_modifier_names, ActionSchema};
pub use config::{ActionSpec, ButtonConfig as Button, DeckConfig, PageConfig, ServerSettings, FONT_SCALE_PERCENT_RANGE};
pub use layout::PhoneLayout;
pub use validation::{validate, ConfigProblem};

pub fn action_schema() -> Vec<ActionSchema> {
    ActionRegistry::builtin().schema()
}

pub fn parse_config(text: &str) -> anyhow::Result<DeckConfig> {
    let mut cfg: DeckConfig = toml::from_str(text).context("parsing config file")?;
    cfg.upgrade_legacy_mirrors();
    Ok(cfg)
}

/// Validates and runs actions that are not part of a saved config; never toggles latches.
pub async fn run_actions(specs: &[ActionSpec]) -> anyhow::Result<()> {
    let registry = ActionRegistry::builtin();
    for spec in specs {
        registry.validate(spec)?;
    }
    for spec in specs {
        registry.run(spec).await?;
    }
    Ok(())
}

struct ButtonRuntime {
    actions: Vec<ActionSpec>,
    state: Option<StateSource>,
}

pub struct Deck {
    layout: PhoneLayout,
    buttons: HashMap<String, ButtonRuntime>,
    registry: ActionRegistry,
    latches: Latches,
    mirrors: HashMap<String, MirrorConfig>,
}

impl Deck {
    pub fn load(path: &Path, previous: Option<&Deck>) -> anyhow::Result<(Deck, ServerSettings)> {
        let text = std::fs::read_to_string(path).context("reading config file")?;
        Self::from_toml(&text, previous)
    }

    fn from_toml(text: &str, previous: Option<&Deck>) -> anyhow::Result<(Deck, ServerSettings)> {
        Self::from_config(parse_config(text)?, previous)
    }

    pub fn from_config(cfg: DeckConfig, previous: Option<&Deck>) -> anyhow::Result<(Deck, ServerSettings)> {
        if let Err(problems) = validate(&cfg) {
            let more = problems.len() - 1;
            let suffix = if more > 0 { format!(" (and {more} more)") } else { String::new() };
            bail!("{}{suffix}", problems[0]);
        }
        let mut buttons = HashMap::new();
        let mut pages = Vec::new();
        let mut mirrors = HashMap::new();
        for page in &cfg.page {
            let mut phone_buttons = Vec::new();
            for button in &page.button {
                if let Some(mirror) = button.mirror_config() {
                    mirrors.insert(button.id.clone(), mirror);
                }
                buttons.insert(button.id.clone(), ButtonRuntime::from_config(button));
                phone_buttons.push(layout::PhoneButton::from_config(button)?);
            }
            pages.push(layout::PhonePage::from_config(page, phone_buttons)?);
        }
        let latch_ids: HashSet<&String> = buttons
            .iter()
            .filter(|(_, b)| b.state == Some(StateSource::Latch))
            .map(|(id, _)| id)
            .collect();
        let carried: HashMap<String, bool> = previous
            .map(|p| p.latches.snapshot())
            .unwrap_or_default()
            .into_iter()
            .filter(|(id, _)| latch_ids.contains(id))
            .collect();
        let layout = PhoneLayout { home: pages[0].id.clone(), pages };
        let deck = Deck { layout, buttons, registry: ActionRegistry::builtin(), latches: Latches::with_initial(carried), mirrors };
        Ok((deck, cfg.server))
    }

    pub fn layout(&self) -> &PhoneLayout {
        &self.layout
    }

    pub fn mirror_config(&self, button_id: &str) -> Option<&MirrorConfig> {
        self.mirrors.get(button_id)
    }

    pub async fn press(&self, button_id: &str) -> anyhow::Result<()> {
        let button = self
            .buttons
            .get(button_id)
            .ok_or_else(|| anyhow!("unknown button {button_id:?}"))?;
        for action in &button.actions {
            self.registry.run(action).await?;
        }
        if button.state == Some(StateSource::Latch) {
            self.latches.toggle(button_id);
        }
        Ok(())
    }

    pub async fn button_states(&self) -> HashMap<String, bool> {
        let system_mute_needed = self.buttons.values().any(|b| b.state == Some(StateSource::SystemMute));
        let system_mute = system_mute_needed && button_state::read_system_mute().await;
        self.buttons
            .iter()
            .filter_map(|(id, button)| {
                let on = match button.state? {
                    StateSource::Latch => self.latches.is_on(id),
                    StateSource::SystemMute => system_mute,
                };
                Some((id.clone(), on))
            })
            .collect()
    }
}

impl ButtonRuntime {
    fn from_config(button: &ButtonConfig) -> Self {
        Self { actions: button.all_actions(), state: button.state }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r##"
        [[page]]
        id = "main"
        columns = 2

        [[page.button]]
        id = "a"
        color = "#ff0000"
        state = "latch"
        action = { type = "hotkey", keys = "ctrl+a" }

        [[page.button]]
        id = "folder"
        open_page = "sub"

        [[page]]
        id = "sub"
        hidden = true

        [[page.button]]
        id = "b"
        actions = [{ type = "delay", ms = 10 }, { type = "hotkey", keys = "ctrl+b" }]
    "##;

    fn load(text: &str) -> anyhow::Result<Deck> {
        Deck::from_toml(text, None).map(|(deck, _)| deck)
    }

    #[test]
    fn builds_pages_without_exposing_actions() {
        let deck = load(PAGE).unwrap();
        let json = serde_json::to_string(deck.layout()).unwrap();
        assert!(json.contains(r#""home":"main""#));
        assert!(json.contains(r#""opens_page":"sub""#));
        assert!(!json.contains("ctrl"));
    }

    #[test]
    fn rejects_duplicate_button_ids_across_pages() {
        let text = format!(
            "{PAGE}\n[[page]]\nid = \"third\"\n[[page.button]]\nid = \"a\"\naction = {{ type = \"delay\", ms = 1 }}\n"
        );
        assert!(load(&text).is_err());
    }

    #[test]
    fn rejects_unknown_action_and_missing_page() {
        let bad_action = "[[page]]\nid = \"p\"\n[[page.button]]\nid = \"a\"\naction = { type = \"teleport\" }\n";
        assert!(load(bad_action).is_err());
        let bad_folder = "[[page]]\nid = \"p\"\n[[page.button]]\nid = \"a\"\nopen_page = \"nowhere\"\n";
        assert!(load(bad_folder).is_err());
    }

    #[test]
    fn rejects_empty_config_and_button_without_behavior() {
        assert!(load("").is_err());
        assert!(load("[[page]]\nid = \"p\"\n[[page.button]]\nid = \"a\"\n").is_err());
    }

    #[test]
    fn rejects_unknown_fields() {
        assert!(load("[[page]]\nid = \"p\"\ncolums = 3\n").is_err());
    }

    const LEGACY_MIRROR_PAGE: &str = r#"
        [[page]]
        id = "p"
        mirror = { preset = "metrolist" }
    "#;

    const METROLIST_PAGE: &str = r#"
        [[page]]
        id = "p"
        free = true
        columns = 10
        rows = 5
        [[page.button]]
        id = "player"
        widget = "metrolist"
        rect = { x = 0, y = 0, w = 6, h = 4 }
    "#;

    #[test]
    fn metrolist_widgets_expose_a_mirror() {
        let deck = load(METROLIST_PAGE).unwrap();
        assert!(deck.mirror_config("player").is_some());
        let json = serde_json::to_string(deck.layout()).unwrap();
        assert!(json.contains(r#""widget":"metrolist""#));
    }

    #[test]
    fn legacy_mirror_pages_become_a_metrolist_widget() {
        let deck = load(LEGACY_MIRROR_PAGE).unwrap();
        assert!(deck.mirror_config("p_mirror").is_some());
        let cfg = parse_config(LEGACY_MIRROR_PAGE).unwrap();
        assert!(cfg.page[0].free && cfg.page[0].mirror.is_none());
    }

    #[test]
    fn metrolist_widgets_reject_grid_pages_bad_settings_and_duplicates() {
        assert!(load(&METROLIST_PAGE.replace("free = true", "")).is_err());
        assert!(load(&METROLIST_PAGE.replace("widget = \"metrolist\"", "widget = \"metrolist\"
fps = 0")).is_err());
        let twice = format!("{METROLIST_PAGE}[[page.button]]
id = \"again\"
widget = \"metrolist\"
rect = {{ x = 6, y = 0, w = 2, h = 2 }}
");
        assert!(load(&twice).is_err());
    }

    #[tokio::test]
    async fn latch_toggles_and_survives_reload() {
        let deck = load(PAGE).unwrap();
        deck.latches.toggle("a");
        assert_eq!(deck.button_states().await.get("a"), Some(&true));
        let (reloaded, _) = Deck::from_toml(PAGE, Some(&deck)).unwrap();
        assert_eq!(reloaded.button_states().await.get("a"), Some(&true));
    }

    #[tokio::test]
    async fn delay_sequence_runs() {
        let deck = load("[[page]]\nid = \"p\"\n[[page.button]]\nid = \"d\"\nactions = [{ type = \"delay\", ms = 5 }, { type = \"delay\", ms = 5 }]\n").unwrap();
        deck.press("d").await.unwrap();
    }
}
