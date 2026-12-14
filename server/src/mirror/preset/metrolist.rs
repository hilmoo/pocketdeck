use super::{MediaCommand, PresetSpec, Region, TapCommand, WheelSlider};
use crate::mirror::window::WindowMatch;

const PROGRESS_LEFT: f64 = 0.057;
const PROGRESS_RIGHT: f64 = 0.943;
const VOLUME_LEFT: f64 = 0.814;
const VOLUME_RIGHT: f64 = 0.939;
const VOLUME_TOUCH_MARGIN: f64 = 0.02;
const VOLUME_Y: f64 = 0.35;
const VOLUME_STEPS: u16 = 20;

pub const SPEC: PresetSpec = PresetSpec {
    name: "metrolist",
    window: WindowMatch { title: "Miniplayer", class: "SunAwtFrame", process_file: "metrolist.exe" },
    media_app_id: "Metrolist.Desktop",
    aspect_ratio: 420.0 / 240.0,
    regions: &[
        Region { left: 0.27, right: 0.375, top: 0.24, bottom: 0.46, command: |_| TapCommand::Media(MediaCommand::Previous) },
        Region { left: 0.375, right: 0.62, top: 0.24, bottom: 0.46, command: |_| TapCommand::Media(MediaCommand::PlayPause) },
        Region { left: 0.625, right: 0.73, top: 0.24, bottom: 0.46, command: |_| TapCommand::Media(MediaCommand::Next) },
        Region {
            left: PROGRESS_LEFT,
            right: PROGRESS_RIGHT,
            top: 0.78,
            bottom: 0.92,
            command: |x| {
                TapCommand::Media(MediaCommand::SeekTo((x - PROGRESS_LEFT) / (PROGRESS_RIGHT - PROGRESS_LEFT)))
            },
        },
        Region {
            left: VOLUME_LEFT - VOLUME_TOUCH_MARGIN,
            right: VOLUME_RIGHT + VOLUME_TOUCH_MARGIN,
            top: 0.24,
            bottom: 0.46,
            command: |x| {
                TapCommand::SetSlider(WheelSlider {
                    x: (VOLUME_LEFT + VOLUME_RIGHT) / 2.0,
                    y: VOLUME_Y,
                    steps: VOLUME_STEPS,
                    level: ((x - VOLUME_LEFT) / (VOLUME_RIGHT - VOLUME_LEFT)).clamp(0.0, 1.0),
                })
            },
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mirror::Preset;

    #[test]
    fn maps_taps_to_media_controls() {
        let at = |x, y| Preset::of(&SPEC).command_at(x, y);
        assert_eq!(at(0.5, 0.35), Some(TapCommand::Media(MediaCommand::PlayPause)));
        assert_eq!(at(0.32, 0.35), Some(TapCommand::Media(MediaCommand::Previous)));
        assert_eq!(at(0.68, 0.35), Some(TapCommand::Media(MediaCommand::Next)));
        assert_eq!(at(0.5, 0.05), None);
    }

    #[test]
    fn progress_taps_become_fractions() {
        let preset = Preset::of(&SPEC);
        let Some(TapCommand::Media(MediaCommand::SeekTo(start))) = preset.command_at(0.057, 0.85) else { panic!() };
        let Some(TapCommand::Media(MediaCommand::SeekTo(middle))) = preset.command_at(0.5, 0.85) else { panic!() };
        assert!(start.abs() < 1e-9);
        assert!((middle - 0.5).abs() < 0.01);
    }

    #[test]
    fn volume_taps_become_slider_levels() {
        let level_at = |x| match Preset::of(&SPEC).command_at(x, 0.35) {
            Some(TapCommand::SetSlider(slider)) => slider.level,
            other => panic!("expected the volume slider, got {other:?}"),
        };
        assert_eq!(level_at(0.8), 0.0);
        assert!((level_at(0.8765) - 0.5).abs() < 0.01);
        assert_eq!(level_at(0.95), 1.0);
    }
}
