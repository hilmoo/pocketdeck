use std::{
    path::PathBuf,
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
            QDC_ALL_PATHS, QDC_ONLY_ACTIVE_PATHS,
        },
        Foundation::{LUID, POINTL, RECT},
        Graphics::Gdi::{
            ChangeDisplaySettingsExW, EnumDisplaySettingsW, CDS_NORESET, CDS_TYPE, CDS_UPDATEREGISTRY,
            DEVMODEW, DISP_CHANGE_SUCCESSFUL, DM_PELSHEIGHT, DM_PELSWIDTH,
            DM_POSITION, ENUM_CURRENT_SETTINGS,
        },
        UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_XVIRTUALSCREEN},
    },
};

const HARDWARE_ID: &str = "MTT1337";
const PATH_ACTIVE: u32 = 1;
const ATTACH_TIMEOUT: Duration = Duration::from_secs(5);
const ATTACH_POLL: Duration = Duration::from_millis(100);
const DETACH_GRACE: Duration = Duration::from_secs(10);
const ATTACHED_MARKER_FILE: &str = "virtual-display-attached";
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
            if wanted_id().is_some_and(|wanted| wanted != path.targetInfo.id) {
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

#[derive(Default)]
struct Lifecycle {
    users: usize,
    detach_epoch: u64,
    attached_by_us: Option<u32>,
}

static LIFECYCLE: Mutex<Lifecycle> = Mutex::new(Lifecycle { users: 0, detach_epoch: 0, attached_by_us: None });
static PINNED: Mutex<Option<u32>> = Mutex::new(None);
static IN_USE: Mutex<Option<u32>> = Mutex::new(None);

/// A virtual display Windows knows about, attached to the desktop or not.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct VirtualDisplay {
    /// Windows' monitor id, which stays the same across attaching, detaching and renumbering of `\\.\DISPLAYn`.
    pub id: u32,
    pub name: String,
    pub attached: bool,
}

/// Restricts PocketDeck to the virtual display with this id; `None` lets it choose.
pub fn pin(id: Option<u32>) {
    *lock(&PINNED) = id;
}

pub fn list() -> Vec<VirtualDisplay> {
    displays().into_iter().map(|display| display.info).collect()
}

/// Keeps the virtual display attached to the desktop while it is held.
/// A display that was already attached when first needed is left attached; one PocketDeck attached is detached again after `DETACH_GRACE`.
pub struct Lease(());

/// Chooses a virtual display, preferring one that is detached, and attaches it, waiting until Windows reports it active.
/// Failures are logged, not returned.
pub fn acquire() -> Lease {
    let mut state = LIFECYCLE.lock().unwrap_or_else(|e| e.into_inner());
    state.users += 1;
    state.detach_epoch += 1;
    if state.users > 1 {
        return Lease(());
    }
    let Some(display) = choose_display() else {
        if let Some(id) = *lock(&PINNED) {
            tracing::warn!("virtual_display {id} is not a virtual display PocketDeck can find");
        }
        return Lease(());
    };
    *lock(&IN_USE) = Some(display.info.id);
    if !display.info.attached {
        match attach(&display).and_then(|()| wait_until_active()) {
            Ok(()) => {
                remember_attached(Some(display.info.id));
                state.attached_by_us = Some(display.info.id);
            }
            Err(err) => tracing::info!("could not attach the virtual display: {err:#}"),
        }
    }
    Lease(())
}

impl Drop for Lease {
    fn drop(&mut self) {
        let epoch = {
            let mut state = LIFECYCLE.lock().unwrap_or_else(|e| e.into_inner());
            state.users -= 1;
            if state.users > 0 {
                return;
            }
            state.detach_epoch += 1;
            if state.attached_by_us.is_none() {
                *lock(&IN_USE) = None;
                return;
            }
            state.detach_epoch
        };
        std::thread::spawn(move || {
            std::thread::sleep(DETACH_GRACE);
            let mut state = LIFECYCLE.lock().unwrap_or_else(|e| e.into_inner());
            if state.users == 0 && state.detach_epoch == epoch {
                detach_if_ours(&mut state);
            }
        });
    }
}

/// Detaches the display now if PocketDeck attached it, including one left behind by a server that was killed.
pub fn release_now() {
    let mut state = LIFECYCLE.lock().unwrap_or_else(|e| e.into_inner());
    state.users = 0;
    if state.attached_by_us.is_none() {
        state.attached_by_us = std::fs::read_to_string(marker_path()).ok().and_then(|text| text.trim().parse().ok());
    }
    detach_if_ours(&mut state);
}

fn detach_if_ours(state: &mut Lifecycle) {
    *lock(&IN_USE) = None;
    let Some(id) = state.attached_by_us.take() else { return };
    remember_attached(None);
    if let Some(display) = displays().into_iter().find(|display| display.info.id == id && display.info.attached) {
        if let Err(err) = detach(&display) {
            tracing::info!("could not detach the virtual display: {err:#}");
        }
    }
}

struct Found {
    info: VirtualDisplay,
    gdi_name: [u16; 32],
}

fn displays() -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    unsafe {
        let (mut path_count, mut mode_count) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ALL_PATHS, &mut path_count, &mut mode_count).ok().is_err() {
            return found;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        if QueryDisplayConfig(QDC_ALL_PATHS, &mut path_count, paths.as_mut_ptr(), &mut mode_count, modes.as_mut_ptr(), None).ok().is_err() {
            return found;
        }
        paths.truncate(path_count as usize);
        for path in paths {
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target.header = header(
                DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(),
                path.targetInfo.adapterId,
                path.targetInfo.id,
            );
            if DisplayConfigGetDeviceInfo(&mut target.header) != 0 || !String::from_utf16_lossy(&target.monitorDevicePath).contains(HARDWARE_ID) {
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
            let attached = path.flags & PATH_ACTIVE != 0;
            let info = VirtualDisplay { id: path.targetInfo.id, name: name_of(&source.viewGdiDeviceName), attached };
            match found.iter_mut().find(|known| known.info.id == info.id) {
                Some(known) if attached && !known.info.attached => *known = Found { info, gdi_name: source.viewGdiDeviceName },
                Some(_) => {}
                None => found.push(Found { info, gdi_name: source.viewGdiDeviceName }),
            }
        }
    }
    found.sort_by_key(|display| display.info.id);
    found
}

fn choose_display() -> Option<Found> {
    let mut candidates = displays();
    if let Some(pinned) = *lock(&PINNED) {
        return candidates.into_iter().find(|display| display.info.id == pinned);
    }
    let index = candidates.iter().position(|display| !display.info.attached).or_else(|| (!candidates.is_empty()).then_some(0))?;
    Some(candidates.swap_remove(index))
}

fn name_of(gdi_name: &[u16; 32]) -> String {
    let end = gdi_name.iter().position(|unit| *unit == 0).unwrap_or(gdi_name.len());
    String::from_utf16_lossy(&gdi_name[..end])
}

fn wanted_id() -> Option<u32> {
    (*lock(&IN_USE)).or(*lock(&PINNED))
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn attach(display: &Found) -> anyhow::Result<()> {
    let right_of_everything = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN) };
    apply(display, WIDTH, HEIGHT, right_of_everything)
}

fn detach(display: &Found) -> anyhow::Result<()> {
    apply(display, 0, 0, 0)
}

fn apply(display: &Found, width: u32, height: u32, x: i32) -> anyhow::Result<()> {
    let mut mode = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
    mode.dmPelsWidth = width;
    mode.dmPelsHeight = height;
    mode.dmFields = DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT;
    mode.Anonymous1.Anonymous2.dmPosition = POINTL { x, y: 0 };
    let staged = unsafe { ChangeDisplaySettingsExW(PCWSTR(display.gdi_name.as_ptr()), Some(&mode), None, CDS_UPDATEREGISTRY | CDS_NORESET, None) };
    if staged != DISP_CHANGE_SUCCESSFUL {
        bail!("staging the display change failed ({})", staged.0);
    }
    let applied = unsafe { ChangeDisplaySettingsExW(PCWSTR::null(), None, None, CDS_TYPE(0), None) };
    if applied != DISP_CHANGE_SUCCESSFUL {
        bail!("applying the display change failed ({})", applied.0);
    }
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    Ok(())
}

fn wait_until_active() -> anyhow::Result<()> {
    let started = Instant::now();
    while started.elapsed() < ATTACH_TIMEOUT {
        if find().is_some() {
            return Ok(());
        }
        std::thread::sleep(ATTACH_POLL);
    }
    bail!("the virtual display did not become active within {} s", ATTACH_TIMEOUT.as_secs())
}

fn marker_path() -> PathBuf {
    crate::app_data::dir().join(ATTACHED_MARKER_FILE)
}

fn remember_attached(id: Option<u32>) {
    let path = marker_path();
    let result = match id {
        Some(id) => std::fs::create_dir_all(crate::app_data::dir()).and_then(|()| std::fs::write(&path, id.to_string())),
        None => std::fs::remove_file(&path).or_else(|err| if err.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(err) }),
    };
    if let Err(err) = result {
        tracing::warn!("could not update {}: {err}", path.display());
    }
}
