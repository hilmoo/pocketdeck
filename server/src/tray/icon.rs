use anyhow::Context;
use tray_icon::Icon;

const SIZE: u32 = 32;
const BLUE: [u8; 4] = [0x4F, 0x8C, 0xFF, 0xFF];
const LIGHT: [u8; 4] = [0xE8, 0xEC, 0xF4, 0xFF];
const TILE: u32 = 12;
const GAP: u32 = 4;
const MARGIN: u32 = 2;

pub fn build() -> anyhow::Result<Icon> {
    Icon::from_rgba(pixels(), SIZE, SIZE).context("building tray icon image")
}

fn pixels() -> Vec<u8> {
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for (row, column, color) in [(0, 0, BLUE), (0, 1, LIGHT), (1, 0, LIGHT), (1, 1, BLUE)] {
        let left = MARGIN + column * (TILE + GAP);
        let top = MARGIN + row * (TILE + GAP);
        for y in top..top + TILE {
            for x in left..left + TILE {
                let offset = ((y * SIZE + x) * 4) as usize;
                rgba[offset..offset + 4].copy_from_slice(&color);
            }
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_four_tiles_on_a_transparent_background() {
        let rgba = pixels();
        assert_eq!(rgba.len(), (SIZE * SIZE * 4) as usize);
        assert_eq!(&rgba[0..4], &[0, 0, 0, 0]);
        let first_tile = ((MARGIN * SIZE + MARGIN) * 4) as usize;
        assert_eq!(&rgba[first_tile..first_tile + 4], &BLUE);
    }
}
