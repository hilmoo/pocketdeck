use super::{MediaCommand, PresetSpec, Region};
use crate::mirror::window::WindowMatch;

const PROGRESS_LEFT: f64 = 0.057;
const PROGRESS_RIGHT: f64 = 0.943;

pub const SPEC: PresetSpec = PresetSpec {
    name: "metrolist",
    window: WindowMatch { title: "Miniplayer", class: "SunAwtFrame", process_file: "metrolist.exe" },
    media_app_id: "Metrolist.Desktop",
    aspect_ratio: 420.0 / 240.0,
    regions: &[
        Region { left: 0.27, right: 0.375, top: 0.24, bottom: 0.46, command: |_| MediaCommand::Previous },
        Region { left: 0.375, right: 0.62, top: 0.24, bottom: 0.46, command: |_| MediaCommand::PlayPause },
        Region { left: 0.625, right: 0.73, top: 0.24, bottom: 0.46, command: |_| MediaCommand::Next },
        Region {
            left: PROGRESS_LEFT,
            right: PROGRESS_RIGHT,
            top: 0.78,
            bottom: 0.92,
            command: |x| MediaCommand::SeekTo((x - PROGRESS_LEFT) / (PROGRESS_RIGHT - PROGRESS_LEFT)),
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
        assert_eq!(at(0.5, 0.35), Some(MediaCommand::PlayPause));
        assert_eq!(at(0.32, 0.35), Some(MediaCommand::Previous));
        assert_eq!(at(0.68, 0.35), Some(MediaCommand::Next));
        assert_eq!(at(0.5, 0.05), None);
    }

    #[test]
    fn progress_taps_become_fractions() {
        let preset = Preset::of(&SPEC);
        let Some(MediaCommand::SeekTo(start)) = preset.command_at(0.057, 0.85) else { panic!() };
        let Some(MediaCommand::SeekTo(middle)) = preset.command_at(0.5, 0.85) else { panic!() };
        assert!(start.abs() < 1e-9);
        assert!((middle - 0.5).abs() < 0.01);
    }
}
