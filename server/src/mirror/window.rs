use std::path::PathBuf;

use super::{preset::WheelSlider, virtual_display};

use anyhow::anyhow;

use windows::{
    core::{BOOL, PWSTR},
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST},
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::{
            HiDpi::{
                GetDpiForMonitor, GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
                MDT_EFFECTIVE_DPI,
            },
            WindowsAndMessaging::{
                EnumWindows, GetClassNameW, GetWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindow,
                IsWindowVisible, SetWindowPos, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
                PostMessageW, GW_CHILD, WHEEL_DELTA, WM_MOUSEMOVE, WM_MOUSEWHEEL,
            },
        },
    },
};

const DEFAULT_DPI: u32 = 96;
const PARKED_POSITION: (i32, i32) = (-20_000, -20_000);
const PARKED_LEFT_THRESHOLD: i32 = -10_000;
const FALLBACK_RESTORE_POSITION: (i32, i32) = (200, 200);
const TEXT_BUFFER_LEN: usize = 256;
const PATH_BUFFER_LEN: usize = 1024;

#[derive(Clone, Copy)]
pub struct WindowMatch {
    pub title: &'static str,
    pub class: &'static str,
    pub process_file: &'static str,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Position {
    pub x: i32,
    pub y: i32,
    pub dpi: u32,
}

pub fn make_process_dpi_aware() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn find(target: &WindowMatch) -> Option<HWND> {
    struct Search<'a> {
        target: &'a WindowMatch,
        found: Option<HWND>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let search = &mut *(lparam.0 as *mut Search);
        if matches(hwnd, search.target) {
            search.found = Some(hwnd);
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut search = Search { target, found: None };
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&mut search as *mut Search as isize));
    }
    search.found
}

pub fn still_exists(hwnd: HWND) -> bool {
    unsafe { IsWindow(Some(hwnd)).as_bool() && IsWindowVisible(hwnd).as_bool() }
}

/// Scrolls with posted messages, which leaves the mouse cursor where it is. The slider is emptied
/// first because its current level cannot be read.
pub fn set_wheel_slider(hwnd: HWND, slider: WheelSlider) -> anyhow::Result<()> {
    // AWT draws into a child canvas, and that is the window that takes mouse input.
    let canvas = unsafe { GetWindow(hwnd, GW_CHILD) }.unwrap_or(hwnd);
    let area = rect(canvas).ok_or_else(|| anyhow!("window rectangle unavailable"))?;
    let x = (f64::from(area.right - area.left) * slider.x) as i32;
    let y = (f64::from(area.bottom - area.top) * slider.y) as i32;
    let post = |message, wparam: usize, lparam| unsafe { PostMessageW(Some(canvas), message, WPARAM(wparam), lparam) };
    let scroll = |delta: i32| {
        // The notch delta is the signed high word of wparam, and the position is in screen coordinates.
        let wparam = (delta << 16) as u32 as usize;
        post(WM_MOUSEWHEEL, wparam, point_lparam(area.left + x, area.top + y))
    };
    // Hovers the slider first, as a real pointer would. Unlike the wheel, this takes client coordinates.
    post(WM_MOUSEMOVE, 0, point_lparam(x, y))?;
    for _ in 0..slider.steps {
        scroll(-(WHEEL_DELTA as i32))?;
    }
    for _ in 0..(f64::from(slider.steps) * slider.level).round() as u16 {
        scroll(WHEEL_DELTA as i32)?;
    }
    Ok(())
}

fn point_lparam(x: i32, y: i32) -> LPARAM {
    LPARAM((((y as u32 & 0xFFFF) << 16) | (x as u32 & 0xFFFF)) as isize)
}

pub fn rect(hwnd: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect).ok()? };
    Some(rect)
}

pub fn is_parked(hwnd: HWND) -> bool {
    let Some(window) = rect(hwnd) else { return false };
    window.left <= PARKED_LEFT_THRESHOLD
        || virtual_display::bounds().is_some_and(|display| {
            let (center_x, center_y) = ((window.left + window.right) / 2, (window.top + window.bottom) / 2);
            (display.left..display.right).contains(&center_x) && (display.top..display.bottom).contains(&center_y)
        })
}

pub fn park(hwnd: HWND, target: &WindowMatch) -> Option<Position> {
    let current = rect(hwnd)?;
    let original = Position { x: current.left, y: current.top, dpi: window_dpi(hwnd) };
    save_original(target, original);
    let destination = parking_position();
    let size_before = size(hwnd);
    move_to(hwnd, destination);
    resize_for_dpi(hwnd, size_before, original.dpi, destination.dpi);
    Some(original)
}

pub fn unpark(hwnd: HWND, target: &WindowMatch, original: Option<Position>) {
    let saved = take_original(target);
    let destination = original.or(saved).unwrap_or_else(|| {
        let fallback = Position { x: FALLBACK_RESTORE_POSITION.0, y: FALLBACK_RESTORE_POSITION.1, dpi: DEFAULT_DPI };
        Position { dpi: monitor_dpi_at(fallback), ..fallback }
    });
    let (size_before, parked_dpi) = (size(hwnd), window_dpi(hwnd));
    move_to(hwnd, destination);
    resize_for_dpi(hwnd, size_before, parked_dpi, destination.dpi);
}

pub fn recover_parked(target: &WindowMatch) {
    if let Some(hwnd) = find(target).filter(|h| is_parked(*h)) {
        unpark(hwnd, target, None);
    }
}

fn parking_position() -> Position {
    let (x, y) = virtual_display::bounds().map_or(PARKED_POSITION, |display| (display.left, display.top));
    let position = Position { x, y, dpi: DEFAULT_DPI };
    Position { dpi: monitor_dpi_at(position), ..position }
}

fn window_dpi(hwnd: HWND) -> u32 {
    match unsafe { GetDpiForWindow(hwnd) } {
        0 => DEFAULT_DPI,
        dpi => dpi,
    }
}

fn monitor_dpi_at(position: Position) -> u32 {
    let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: position.x, y: position.y }, MONITOR_DEFAULTTONEAREST);
        match GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) {
            Ok(()) if dpi_x > 0 => dpi_x,
            _ => DEFAULT_DPI,
        }
    }
}

fn size(hwnd: HWND) -> Option<(i32, i32)> {
    rect(hwnd).map(|r| (r.right - r.left, r.bottom - r.top))
}

/// Windows may or may not rescale the window itself when it changes monitor, so the size is set explicitly from the size before the move.
fn resize_for_dpi(hwnd: HWND, size_before_move: Option<(i32, i32)>, from_dpi: u32, to_dpi: u32) {
    let Some((width, height)) = size_before_move else { return };
    let scaled = |length: i32| (i64::from(length) * i64::from(to_dpi) / i64::from(from_dpi)) as i32;
    unsafe {
        let _ = SetWindowPos(hwnd, None, 0, 0, scaled(width), scaled(height), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

fn move_to(hwnd: HWND, position: Position) {
    unsafe {
        let _ = SetWindowPos(hwnd, None, position.x, position.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

fn matches(hwnd: HWND, target: &WindowMatch) -> bool {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        let mut title = [0u16; TEXT_BUFFER_LEN];
        let mut class = [0u16; TEXT_BUFFER_LEN];
        let title_len = GetWindowTextW(hwnd, &mut title) as usize;
        let class_len = GetClassNameW(hwnd, &mut class) as usize;
        String::from_utf16_lossy(&title[..title_len]) == target.title
            && String::from_utf16_lossy(&class[..class_len]) == target.class
            && process_file_name(hwnd).is_some_and(|name| name == target.process_file)
    }
}

fn process_file_name(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; PATH_BUFFER_LEN];
        let mut len = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut len);
        let _ = CloseHandle(process);
        result.ok()?;
        let path = String::from_utf16_lossy(&buffer[..len as usize]);
        path.rsplit(['\\', '/']).next().map(str::to_ascii_lowercase)
    }
}

fn original_position_file(target: &WindowMatch) -> PathBuf {
    std::env::temp_dir().join(format!("pocketdeck-parked-{}.txt", target.process_file))
}

fn save_original(target: &WindowMatch, position: Position) {
    let _ = std::fs::write(original_position_file(target), format!("{},{},{}", position.x, position.y, position.dpi));
}

fn take_original(target: &WindowMatch) -> Option<Position> {
    let file = original_position_file(target);
    let text = std::fs::read_to_string(&file).ok()?;
    let _ = std::fs::remove_file(file);
    let mut parts = text.split(',').map(|part| part.trim().parse::<i64>().ok());
    let (x, y) = (parts.next()??, parts.next()??);
    let dpi = parts.next().flatten().filter(|dpi| *dpi > 0).map_or(DEFAULT_DPI, |dpi| dpi as u32);
    Some(Position { x: x as i32, y: y as i32, dpi })
}
