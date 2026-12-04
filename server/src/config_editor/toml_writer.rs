use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, Value};

use crate::{
    deck::{ActionSpec, Button, DeckConfig, PageConfig},
    grid_rect::GridRect,
};

/// The shape the writer emits: a lone action becomes `action`, several become `actions`.
pub fn canonical(cfg: &DeckConfig) -> DeckConfig {
    let mut cfg = cfg.clone();
    for button in cfg.page.iter_mut().flat_map(|page| page.button.iter_mut()) {
        let mut actions = button.all_actions();
        button.action = if actions.len() == 1 { actions.pop() } else { None };
        button.actions = if button.action.is_some() { Vec::new() } else { actions };
    }
    cfg
}

pub fn render(cfg: &DeckConfig) -> String {
    let cfg = canonical(cfg);
    let mut doc = DocumentMut::new();
    let mut server = Table::new();
    server.insert("bind", Item::Value(cfg.server.bind.to_string().into()));
    server.insert("port", Item::Value(i64::from(cfg.server.port).into()));
    if let Some(id) = cfg.server.virtual_display {
        server.insert("virtual_display", Item::Value(i64::from(id).into()));
    }
    doc.insert("server", Item::Table(server));
    let mut pages = ArrayOfTables::new();
    for page in &cfg.page {
        pages.push(page_table(page));
    }
    if !pages.is_empty() {
        doc.insert("page", Item::ArrayOfTables(pages));
    }
    format!("{}\n", separate_tables(&doc.to_string()))
}

fn page_table(page: &PageConfig) -> Table {
    let mut table = Table::new();
    table.insert("id", string(&page.id));
    if !page.title.is_empty() {
        table.insert("title", string(&page.title));
    }
    table.insert("columns", Item::Value(i64::from(page.columns).into()));
    for (key, value) in [("rows", page.rows), ("portrait_columns", page.portrait_columns), ("portrait_rows", page.portrait_rows)] {
        if let Some(value) = value {
            table.insert(key, Item::Value(i64::from(value).into()));
        }
    }
    if page.hidden {
        table.insert("hidden", Item::Value(true.into()));
    }
    if page.free {
        table.insert("free", Item::Value(true.into()));
    }
    if let Some(back) = &page.back {
        table.insert("back", Item::Value(Value::InlineTable(rect_table(back))));
    }
    if !page.show_back {
        table.insert("show_back", Item::Value(false.into()));
    }
    if !page.back_label {
        table.insert("back_label", Item::Value(false.into()));
    }
    if !page.button.is_empty() {
        let mut buttons = ArrayOfTables::new();
        for button in &page.button {
            buttons.push(button_table(button));
        }
        table.insert("button", Item::ArrayOfTables(buttons));
    }
    table
}

fn button_table(button: &Button) -> Table {
    let mut table = Table::new();
    table.insert("id", string(&button.id));
    if !button.widget.is_default() {
        table.insert("widget", string(button.widget.name()));
    }
    if let Some(format) = &button.format {
        table.insert("format", string(format));
    }
    if let Some(scale) = button.font_scale {
        table.insert("font_scale", Item::Value(i64::from(scale).into()));
    }
    if let Some(hide) = button.hide_on_pc {
        table.insert("hide_on_pc", Item::Value(hide.into()));
    }
    for (key, value) in [("fps", button.fps.map(i64::from)), ("quality", button.quality.map(i64::from))] {
        if let Some(value) = value {
            table.insert(key, Item::Value(value.into()));
        }
    }
    if !button.label.is_empty() {
        table.insert("label", string(&button.label));
    }
    if let Some(icon) = &button.icon {
        table.insert("icon", string(icon));
    }
    if let Some(color) = &button.color {
        table.insert("color", string(color));
    }
    if let Some(rect) = &button.rect {
        table.insert("rect", Item::Value(Value::InlineTable(rect_table(rect))));
    }
    if let Some(state) = &button.state {
        table.insert("state", string(&enum_name(state)));
    }
    if let Some(action) = &button.action {
        table.insert("action", Item::Value(Value::InlineTable(action_table(action))));
    }
    if !button.actions.is_empty() {
        let mut array = Array::new();
        for action in &button.actions {
            array.push(Value::InlineTable(action_table(action)));
        }
        array.fmt();
        table.insert("actions", Item::Value(Value::Array(array)));
    }
    if let Some(target) = &button.open_page {
        table.insert("open_page", string(target));
    }
    table
}

fn rect_table(rect: &GridRect) -> InlineTable {
    let mut inline = InlineTable::new();
    for (name, value) in [("x", rect.x), ("y", rect.y), ("w", rect.w), ("h", rect.h)] {
        inline.insert(name, i64::from(value).into());
    }
    inline.fmt();
    inline
}

fn action_table(action: &ActionSpec) -> InlineTable {
    let mut inline = InlineTable::new();
    inline.insert("type", text_value(&action.kind));
    for (name, value) in &action.params {
        if let Some(value) = json_value(value) {
            inline.insert(name, value);
        }
    }
    inline.fmt();
    inline
}

fn enum_name<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

fn json_value(value: &serde_json::Value) -> Option<Value> {
    Some(match value {
        serde_json::Value::Bool(b) => (*b).into(),
        serde_json::Value::String(s) => text_value(s),
        serde_json::Value::Number(n) => match n.as_i64() {
            Some(i) => i.into(),
            None => float_value(n.as_f64()?),
        },
        _ => return None,
    })
}

fn float_value(value: f64) -> Value {
    let shortest: f64 = format!("{}", value as f32).parse().unwrap_or(value);
    shortest.into()
}

fn string(text: &str) -> Item {
    Item::Value(text_value(text))
}

/// Windows paths read better in literal quotes, so strings with backslashes use them when TOML allows it.
fn text_value(text: &str) -> Value {
    let literal_ok = text.contains('\\') && !text.contains('\'') && !text.chars().any(char::is_control);
    if literal_ok {
        if let Ok(value) = format!("'{text}'").parse::<Value>() {
            return value;
        }
    }
    Value::from(text)
}

/// toml_edit prints table headers back to back; a blank line between tables matches the hand-written files.
fn separate_tables(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        if line.starts_with('[') && !out.is_empty() && !out.ends_with("\n\n") {
            out.push('\n');
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deck::parse_config;

    const EXAMPLE: &str = include_str!("../../../config/example.toml");

    #[test]
    fn round_trips_the_example_config() {
        let cfg = parse_config(EXAMPLE).unwrap();
        let rendered = render(&cfg);
        assert_eq!(parse_config(&rendered).unwrap(), canonical(&cfg));
    }

    #[test]
    fn rendering_is_stable() {
        let rendered = render(&parse_config(EXAMPLE).unwrap());
        assert_eq!(render(&parse_config(&rendered).unwrap()), rendered);
    }

    #[test]
    fn renders_the_hand_written_style() {
        let text = "[[page]]\nid = \"p\"\n[[page.button]]\nid = \"a\"\nstate = \"latch\"\nactions = [{ type = \"delay\", ms = 5 }, { type = \"command\", command = 'echo x> %TEMP%\\f.txt', hidden = true }]\n[[page.button]]\nid = \"b\"\naction = { type = \"hotkey\", keys = \"ctrl+a\" }\n";
        let expected = "[server]\nbind = \"0.0.0.0\"\nport = 8787\n\n[[page]]\nid = \"p\"\ncolumns = 4\n\n[[page.button]]\nid = \"a\"\nstate = \"latch\"\nactions = [{ type = \"delay\", ms = 5 }, { type = \"command\", command = 'echo x> %TEMP%\\f.txt', hidden = true }]\n\n[[page.button]]\nid = \"b\"\naction = { type = \"hotkey\", keys = \"ctrl+a\" }\n";
        assert_eq!(render(&parse_config(text).unwrap()), expected);
    }

    #[test]
    fn display_widgets_keep_their_type_and_format() {
        let text = "[[page]]
id = \"p\"
[[page.button]]
id = \"c\"
widget = \"clock\"
format = \"12h\"
";
        let rendered = render(&parse_config(text).unwrap());
        assert!(rendered.contains("[[page.button]]
id = \"c\"
widget = \"clock\"
format = \"12h\"
"));
    }

    #[test]
    fn the_pinned_virtual_display_survives_a_round_trip() {
        let cfg = parse_config("[server]
virtual_display = 256
[[page]]
id = \"p\"
").unwrap();
        assert_eq!(cfg.server.virtual_display, Some(256));
        assert!(render(&cfg).contains("virtual_display = 256"));
        assert!(!render(&parse_config("[[page]]
id = \"p\"
").unwrap()).contains("virtual_display"));
    }

    #[test]
    fn single_action_lists_collapse_to_action() {
        let cfg = parse_config("[[page]]\nid = \"p\"\n[[page.button]]\nid = \"a\"\nactions = [{ type = \"delay\", ms = 1 }]\n").unwrap();
        assert!(render(&cfg).contains("action = { type = \"delay\", ms = 1 }"));
    }
}
