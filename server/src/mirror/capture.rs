use std::ffi::c_void;

use anyhow::{anyhow, bail};
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use windows::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    },
    Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS},
};

use super::window;

const PW_RENDERFULLCONTENT: u32 = 2;
const BYTES_PER_PIXEL: usize = 4;

pub struct Snapshot {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub jpeg: Vec<u8>,
}

pub fn snapshot(hwnd: HWND) -> anyhow::Result<Snapshot> {
    let rect = window::rect(hwnd).ok_or_else(|| anyhow!("window rectangle unavailable"))?;
    let (width, height) = ((rect.right - rect.left) as i32, (rect.bottom - rect.top) as i32);
    if width <= 0 || height <= 0 {
        bail!("window has no area");
    }
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let header = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let result = match bitmap {
            Ok(bitmap) => {
                let previous = SelectObject(memory, HGDIOBJ(bitmap.0));
                let painted = PrintWindow(hwnd, memory, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool();
                let length = width as usize * height as usize * BYTES_PER_PIXEL;
                let bgra = painted.then(|| std::slice::from_raw_parts(bits as *const u8, length).to_vec());
                SelectObject(memory, previous);
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
                bgra.ok_or_else(|| anyhow!("PrintWindow failed"))
            }
            Err(err) => Err(anyhow!("CreateDIBSection failed: {err}")),
        };
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        result.map(|bgra| Snapshot { width: width as u32, height: height as u32, bgra })
    }
}

pub fn encode(snapshot: &Snapshot, quality: u8) -> anyhow::Result<Frame> {
    let rgb: Vec<u8> = snapshot
        .bgra
        .chunks_exact(BYTES_PER_PIXEL)
        .flat_map(|px| [px[2], px[1], px[0]])
        .collect();
    let mut jpeg = Vec::new();
    let mut encoder = Encoder::new(&mut jpeg, quality);
    encoder.set_sampling_factor(SamplingFactor::R_4_4_4);
    encoder.encode(&rgb, snapshot.width as u16, snapshot.height as u16, ColorType::Rgb)?;
    Ok(Frame { width: snapshot.width, height: snapshot.height, jpeg })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_bgra_pixels_as_jpeg() {
        let snapshot = Snapshot { width: 8, height: 8, bgra: vec![200; 8 * 8 * BYTES_PER_PIXEL] };
        let frame = encode(&snapshot, 80).unwrap();
        assert_eq!(&frame.jpeg[..2], &[0xFF, 0xD8]);
        assert_eq!((frame.width, frame.height), (8, 8));
    }
}
