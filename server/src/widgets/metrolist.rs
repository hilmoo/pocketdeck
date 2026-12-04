use super::WidgetSpec;
use crate::mirror::Preset;

pub const SPEC: WidgetSpec = WidgetSpec {
    name: "metrolist",
    interactive: false,
    formats: &[],
    text_scale: false,
    mirrors: Some(Preset::of(&crate::mirror::METROLIST)),
};
