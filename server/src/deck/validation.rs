use std::{collections::HashSet, fmt};

use serde::Serialize;

use super::{
    actions::ActionRegistry,
    config::{ButtonConfig, DeckConfig, PageConfig, FONT_SCALE_PERCENT_RANGE},
    layout,
};
use crate::icon_library;

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct ConfigProblem {
    pub page: Option<String>,
    pub button: Option<String>,
    pub field: Option<String>,
    pub message: String,
}

impl ConfigProblem {
    fn general(message: impl Into<String>) -> Self {
        Self { page: None, button: None, field: None, message: message.into() }
    }

    fn on_page(page: &PageConfig, field: Option<&str>, message: impl Into<String>) -> Self {
        Self { page: Some(page.id.clone()), button: None, field: field.map(str::to_owned), message: message.into() }
    }

    fn on_button(page: &PageConfig, button: &ButtonConfig, field: Option<&str>, message: impl Into<String>) -> Self {
        Self {
            page: Some(page.id.clone()),
            button: Some(button.id.clone()),
            field: field.map(str::to_owned),
            message: message.into(),
        }
    }
}

impl fmt::Display for ConfigProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.button, &self.page) {
            (Some(button), Some(page)) => write!(f, "button {button:?} on page {page:?}: {}", self.message),
            (None, Some(page)) => write!(f, "page {page:?}: {}", self.message),
            _ => f.write_str(&self.message),
        }
    }
}

/// Every problem in the config, using the same rules the loader enforces.
pub fn validate(cfg: &DeckConfig) -> Result<(), Vec<ConfigProblem>> {
    let registry = ActionRegistry::builtin();
    let mut problems = Vec::new();
    if cfg.page.is_empty() {
        problems.push(ConfigProblem::general("config needs at least one [[page]]"));
    }
    let mut page_ids = HashSet::new();
    for page in &cfg.page {
        if page.id.trim().is_empty() {
            problems.push(ConfigProblem::on_page(page, Some("id"), "id must not be empty"));
        } else if !page_ids.insert(page.id.as_str()) {
            problems.push(ConfigProblem::on_page(page, Some("id"), format!("duplicate page id {:?}", page.id)));
        }
    }
    let mut button_ids = HashSet::new();
    for page in &cfg.page {
        check_page(page, &mut problems);
        for button in &page.button {
            if button.id.trim().is_empty() {
                problems.push(ConfigProblem::on_button(page, button, Some("id"), "id must not be empty"));
            } else if !button_ids.insert(button.id.as_str()) {
                problems.push(ConfigProblem::on_button(page, button, Some("id"), format!("duplicate button id {:?}", button.id)));
            }
            check_button(page, button, &registry, &page_ids, &mut problems);
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

fn check_page(page: &PageConfig, problems: &mut Vec<ConfigProblem>) {
    for (field, value) in [
        ("columns", Some(page.columns)),
        ("rows", page.rows),
        ("portrait_columns", page.portrait_columns),
        ("portrait_rows", page.portrait_rows),
    ] {
        if value == Some(0) {
            problems.push(ConfigProblem::on_page(page, Some(field), format!("{field} must be at least 1")));
        }
    }
    if page.free {
        check_free_page(page, problems);
    }
    let Some(mirror) = &page.mirror else { return };
    for (field, message) in mirror.problems() {
        problems.push(ConfigProblem::on_page(page, Some(field), format!("mirror: {message}")));
    }
    if !page.free && !page.button.is_empty() {
        problems.push(ConfigProblem::on_page(page, Some("mirror"), "has a mirror, so it cannot also have buttons (unless it is a free-form page)"));
    }
}

fn check_free_page(page: &PageConfig, problems: &mut Vec<ConfigProblem>) {
    let Some(rows) = page.rows else {
        problems.push(ConfigProblem::on_page(page, Some("rows"), "a free-form page needs rows"));
        return;
    };
    if let Some(message) = page.back.filter(|_| page.show_back).and_then(|rect| rect.problem_within(page.columns, rows)) {
        problems.push(ConfigProblem::on_page(page, Some("back"), format!("back button: {message}")));
    }
    let Some(mirror) = &page.mirror else { return };
    match mirror.rect {
        None => problems.push(ConfigProblem::on_page(page, Some("mirror"), "mirror: a free-form page needs a rect")),
        Some(rect) => {
            if let Some(message) = rect.problem_within(page.columns, rows) {
                problems.push(ConfigProblem::on_page(page, Some("mirror"), format!("mirror: {message}")));
            }
        }
    }
}

fn check_display_widget(button: &ButtonConfig, report: &mut impl FnMut(&str, String)) {
    let name = button.widget.name();
    if !button.all_actions().is_empty() || button.open_page.is_some() {
        report("actions", format!("a {name} widget cannot have actions or open_page"));
    }
    if button.state.is_some() {
        report("state", format!("a {name} widget cannot have a state"));
    }
    if let Some(format) = button.format.as_deref().filter(|format| !button.widget.formats().contains(format)) {
        report("format", format!("{name} format {format:?} must be one of {}", button.widget.formats().join(", ")));
    }
    if let Some(scale) = button.font_scale.filter(|scale| !FONT_SCALE_PERCENT_RANGE.contains(scale)) {
        report(
            "font_scale",
            format!("font_scale {scale} must be between {} and {} (percent)", FONT_SCALE_PERCENT_RANGE.start(), FONT_SCALE_PERCENT_RANGE.end()),
        );
    }
}

fn check_button(
    page: &PageConfig,
    button: &ButtonConfig,
    registry: &ActionRegistry,
    page_ids: &HashSet<&str>,
    problems: &mut Vec<ConfigProblem>,
) {
    let mut report = |field: &str, message: String| problems.push(ConfigProblem::on_button(page, button, Some(field), message));
    if let Some(color) = &button.color {
        if !layout::is_hex_color(color) {
            report("color", format!("color {color:?} must look like #rgb or #rrggbb"));
        }
    }
    if let Some(name) = button.icon.as_deref().filter(|name| !name.is_empty()) {
        if let Err(err) = icon_library::check(name) {
            report("icon", err.to_string());
        }
    }
    if page.free {
        match (button.rect, page.rows) {
            (None, _) => report("rect", "a free-form page needs a rect".into()),
            (Some(rect), Some(rows)) => {
                if let Some(message) = rect.problem_within(page.columns, rows) {
                    report("rect", message);
                }
            }
            (Some(_), None) => {}
        }
    }
    if button.widget.is_button() {
        if button.format.is_some() {
            report("format", "only the clock and date widgets have a format".into());
        }
        if button.font_scale.is_some() {
            report("font_scale", "only the clock and date widgets have a font_scale".into());
        }
    } else {
        check_display_widget(button, &mut report);
        return;
    }
    let actions = button.all_actions();
    match (&button.open_page, actions.is_empty()) {
        (Some(_), false) => report("open_page", "use either open_page or actions, not both".into()),
        (None, true) => report("actions", "needs action, actions or open_page".into()),
        (Some(target), true) => {
            if !page_ids.contains(target.as_str()) {
                report("open_page", format!("open_page {target:?} does not exist"));
            }
            if button.state.is_some() {
                report("state", "open_page buttons cannot have a state".into());
            }
        }
        (None, false) => {}
    }
    for (index, action) in actions.iter().enumerate() {
        if let Err(err) = registry.validate(action) {
            report(&format!("actions[{index}]"), format!("{err:#}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> DeckConfig {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn collects_all_problems_with_locations() {
        let cfg = parse(
            "[[page]]
id = \"p\"
columns = 0
[[page.button]]
id = \"a\"
color = \"red\"
[[page.button]]
id = \"b\"
open_page = \"nowhere\"
",
        );
        let problems = validate(&cfg).unwrap_err();
        let fields: Vec<_> = problems.iter().map(|p| (p.button.as_deref(), p.field.as_deref())).collect();
        assert!(fields.contains(&(None, Some("columns"))));
        assert!(fields.contains(&(Some("a"), Some("color"))));
        assert!(fields.contains(&(Some("a"), Some("actions"))));
        assert!(fields.contains(&(Some("b"), Some("open_page"))));
    }

    #[test]
    fn problem_text_matches_the_loader_style() {
        let cfg = parse("[[page]]
id = \"p\"
[[page.button]]
id = \"a\"
");
        let problems = validate(&cfg).unwrap_err();
        assert_eq!(problems[0].to_string(), "button \"a\" on page \"p\": needs action, actions or open_page");
    }

    #[test]
    fn clock_and_date_widgets_need_no_action_but_reject_one() {
        let ok = "[[page]]
id = \"p\"
[[page.button]]
id = \"c\"
widget = \"clock\"
format = \"12h\"
[[page.button]]
id = \"d\"
widget = \"date\"
";
        assert!(validate(&parse(ok)).is_ok());
        let bad = "[[page]]
id = \"p\"
[[page.button]]
id = \"c\"
widget = \"clock\"
format = \"long\"
action = { type = \"delay\", ms = 1 }
[[page.button]]
id = \"b\"
format = \"12h\"
action = { type = \"delay\", ms = 1 }
";
        let fields: Vec<_> = validate(&parse(bad)).unwrap_err().into_iter().map(|p| (p.button, p.field)).collect();
        assert!(fields.contains(&(Some("c".into()), Some("actions".into()))));
        assert!(fields.contains(&(Some("c".into()), Some("format".into()))));
        assert!(fields.contains(&(Some("b".into()), Some("format".into()))));
    }

    #[test]
    fn accepts_a_valid_config() {
        assert!(validate(&parse("[[page]]
id = \"p\"
[[page.button]]
id = \"a\"
action = { type = \"delay\", ms = 1 }
")).is_ok());
    }

    const FREE_PAGE: &str = "[[page]]
id = \"p\"
free = true
columns = 10
rows = 5
back = { x = 0, y = 0, w = 2, h = 1 }
mirror = { preset = \"metrolist\", rect = { x = 2, y = 1, w = 6, h = 3 } }
[[page.button]]
id = \"a\"
rect = { x = 8, y = 0, w = 2, h = 1 }
action = { type = \"delay\", ms = 1 }
";

    #[test]
    fn free_pages_allow_a_mirror_with_buttons() {
        assert!(validate(&parse(FREE_PAGE)).is_ok());
    }

    #[test]
    fn a_hidden_back_button_is_not_checked_against_the_grid() {
        let bad_but_off = FREE_PAGE.replace("x = 0, y = 0, w = 2, h = 1 }
mirror", "x = 0, y = 0, w = 2, h = 9 }
show_back = false
mirror");
        assert_ne!(bad_but_off, FREE_PAGE);
        assert!(validate(&parse(&bad_but_off)).is_ok());
    }

    #[test]
    fn free_pages_need_rows_and_rects_that_fit() {
        let fields = |text: &str| -> Vec<(Option<String>, Option<String>)> {
            validate(&parse(text)).unwrap_err().into_iter().map(|p| (p.button, p.field)).collect()
        };
        let no_rows = FREE_PAGE.replace("rows = 5
", "");
        assert!(fields(&no_rows).contains(&(None, Some("rows".into()))));
        let no_rect = FREE_PAGE.replace("rect = { x = 8, y = 0, w = 2, h = 1 }
", "");
        assert!(fields(&no_rect).contains(&(Some("a".into()), Some("rect".into()))));
        let outside = FREE_PAGE.replace("x = 8, y = 0", "x = 9, y = 0");
        assert!(fields(&outside).contains(&(Some("a".into()), Some("rect".into()))));
        let bad_back = FREE_PAGE.replace("x = 0, y = 0, w = 2, h = 1 }
mirror", "x = 0, y = 0, w = 2, h = 9 }
mirror");
        assert!(fields(&bad_back).contains(&(None, Some("back".into()))));
    }
}
