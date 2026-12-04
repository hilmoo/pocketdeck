use super::WidgetSpec;

pub const SPEC: WidgetSpec = WidgetSpec {
    name: "clock",
    interactive: false,
    formats: &["24h", "12h", "24h_seconds", "12h_seconds"],
    text_scale: true,
    mirrors: None,
};
