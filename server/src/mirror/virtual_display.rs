use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use anyhow::{anyhow, bail};
use windows::{
    core::PCWSTR,
    Win32::{
        Devices::Display::{
            DisplayConfigGetDeviceInfo, DisplayConfigSetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
            DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
            DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_DEVICE_INFO_TYPE, DISPLAYCONFIG_MODE_INFO,
            DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
            QDC_ONLY_ACTIVE_PATHS,
        },
        Foundation::{LUID, RECT},
        Graphics::Gdi::{
            ChangeDisplaySettingsExW, EnumDisplaySettingsW, CDS_TYPE, DEVMODEW, DISP_CHANGE_SUCCESSFUL, DM_PELSHEIGHT,
            DM_PELSWIDTH, ENUM_CURRENT_SETTINGS,
        },
    },
};

const HARDWARE_ID: &str = "MTT1337";
const WIDTH: u32 = 3840;
const HEIGHT: u32 = 2160;
pub const SCALE_PERCENT: u32 = 300;
const SCALE_STEPS_PERCENT: [u32; 12] = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500];
const CACHE_LIFETIME: Duration = Duration::from_secs(2);

// Undocumented DisplayConfig request types that Windows Settings itself uses for per-display scale.
const GET_SOURCE_DPI_SCALE: DISPLAYCONFIG_DEVICE_INFO_TYPE = DISPLAYCONFIG_DEVICE_INFO_TYPE(-3);
const SET_SOURCE_DPI_SCALE: DISPLAYCONFIG_DEVICE_INFO_TYPE = DISPLAYCONFIG_DEVICE_INFO_TYPE(-4);

#[repr(C)]
struct SourceDpiScaleRange {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    min_relative: i32,
    current_relative: i32,
    max_relative: i32,
}

#[repr(C)]
struct SourceDpiScaleSet {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    relative: i32,
}

#[derive(Clone, Copy)]
struct Display {
    gdi_name: [u16; 32],
    adapter: LUID,
    source_id: u32,
}

static CACHE: Mutex<Option<(Instant, Option<Display>)>> = Mutex::new(None);

pub fn bounds() -> Option<RECT> {
    let display = cached()?;
    let mode = current_mode(&display.gdi_name)?;
    let position = unsafe { mode.Anonymous1.Anonymous2.dmPosition };
    Some(RECT {
        left: position.x,
        top: position.y,
        right: position.x + mode.dmPelsWidth as i32,
        bottom: position.y + mode.dmPelsHeight as i32,
    })
}

/// Switches the virtual display to a resolution that allows `SCALE_PERCENT`, then applies that scale.
/// Windows caps the scale by resolution (175% at 1080p), so the resolution is raised first.
pub fn prepare() -> anyhow::Result<()> {
    let display = find().ok_or_else(|| anyhow!("virtual display {HARDWARE_ID} not found"))?;
    let mut mode = current_mode(&display.gdi_name).ok_or_else(|| anyhow!("reading the display mode failed"))?;
    if mode.dmPelsWidth != WIDTH || mode.dmPelsHeight != HEIGHT {
        mode.dmPelsWidth = WIDTH;
        mode.dmPelsHeight = HEIGHT;
        mode.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT;
        let result = unsafe { ChangeDisplaySettingsExW(PCWSTR(display.gdi_name.as_ptr()), Some(&mode), None, CDS_TYPE(0), None) };
        if result != DISP_CHANGE_SUCCESSFUL {
            bail!("switching the virtual display to {WIDTH}x{HEIGHT} failed ({})", result.0);
        }
        *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    let display = find().ok_or_else(|| anyhow!("virtual display {HARDWARE_ID} disappeared"))?;
    set_scale(&display, SCALE_PERCENT)
}

fn cached() -> Option<Display> {
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, display)) = *cache {
        if at.elapsed() < CACHE_LIFETIME {
            return display;
        }
    }
    let display = find();
    *cache = Some((Instant::now(), display));
    display
}

fn current_mode(gdi_name: &[u16; 32]) -> Option<DEVMODEW> {
    let mut mode = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
    unsafe { EnumDisplaySettingsW(PCWSTR(gdi_name.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode).as_bool().then_some(mode) }
}

fn find() -> Option<Display> {
    unsafe {
        let (mut path_count, mut mode_count) = (0u32, 0u32);
        GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count).ok().ok()?;
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut path_count, paths.as_mut_ptr(), &mut mode_count, modes.as_mut_ptr(), None)
            .ok()
            .ok()?;
        paths.truncate(path_count as usize);
        for path in paths {
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target.header = header(
                DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(),
                path.targetInfo.adapterId,
                path.targetInfo.id,
            );
            if DisplayConfigGetDeviceInfo(&mut target.header) != 0 {
                continue;
            }
            if !String::from_utf16_lossy(&target.monitorDevicePath).contains(HARDWARE_ID) {
                continue;
            }
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header = header(
                DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(),
                path.sourceInfo.adapterId,
                path.sourceInfo.id,
            );
            if DisplayConfigGetDeviceInfo(&mut source.header) != 0 {
                continue;
            }
            return Some(Display { gdi_name: source.viewGdiDeviceName, adapter: path.sourceInfo.adapterId, source_id: path.sourceInfo.id });
        }
        None
    }
}

fn set_scale(display: &Display, percent: u32) -> anyhow::Result<()> {
    let wanted = SCALE_STEPS_PERCENT
        .iter()
        .position(|step| *step == percent)
        .ok_or_else(|| anyhow!("{percent}% is not a Windows scale step"))? as i32;
    unsafe {
        let mut range = SourceDpiScaleRange {
            header: header(GET_SOURCE_DPI_SCALE, std::mem::size_of::<SourceDpiScaleRange>(), display.adapter, display.source_id),
            min_relative: 0,
            current_relative: 0,
            max_relative: 0,
        };
        if DisplayConfigGetDeviceInfo(&mut range.header) != 0 {
            bail!("reading the display scale range failed");
        }
        let recommended = -range.min_relative;
        let relative = (wanted - recommended).min(range.max_relative);
        if relative == range.current_relative {
            return Ok(());
        }
        let mut request = SourceDpiScaleSet {
            header: header(SET_SOURCE_DPI_SCALE, std::mem::size_of::<SourceDpiScaleSet>(), display.adapter, display.source_id),
            relative,
        };
        if DisplayConfigSetDeviceInfo(&mut request.header) != 0 {
            bail!("setting the display scale failed");
        }
    }
    Ok(())
}

fn header(kind: DISPLAYCONFIG_DEVICE_INFO_TYPE, size: usize, adapter: LUID, id: u32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: kind, size: size as u32, adapterId: adapter, id }
}
