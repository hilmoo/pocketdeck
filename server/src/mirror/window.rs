use std::path::PathBuf;

use windows::{
    core::{BOOL, PWSTR},
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, RECT},
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindow,
            IsWindowVisible, SetProcessDPIAware, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
        },
    },
};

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
}

pub fn make_process_dpi_aware() {
    unsafe {
        let _ = SetProcessDPIAware();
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

pub fn process_id(hwnd: HWND) -> u32 {
    let mut process_id = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut process_id)) };
    process_id
}

pub fn rect(hwnd: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect).ok()? };
    Some(rect)
}

pub fn is_parked(hwnd: HWND) -> bool {
    rect(hwnd).is_some_and(|r| r.left <= PARKED_LEFT_THRESHOLD)
}

pub fn park(hwnd: HWND, target: &WindowMatch) -> Option<Position> {
    let current = rect(hwnd)?;
    let original = Position { x: current.left, y: current.top };
    save_original(target, original);
    move_to(hwnd, Position { x: PARKED_POSITION.0, y: PARKED_POSITION.1 });
    Some(original)
}

pub fn unpark(hwnd: HWND, target: &WindowMatch, original: Option<Position>) {
    let saved = take_original(target);
    let destination = original.or(saved).unwrap_or(Position {
        x: FALLBACK_RESTORE_POSITION.0,
        y: FALLBACK_RESTORE_POSITION.1,
    });
    move_to(hwnd, destination);
}

pub fn recover_parked(target: &WindowMatch) {
    if let Some(hwnd) = find(target).filter(|h| is_parked(*h)) {
        unpark(hwnd, target, None);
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
    let _ = std::fs::write(original_position_file(target), format!("{},{}", position.x, position.y));
}

fn take_original(target: &WindowMatch) -> Option<Position> {
    let file = original_position_file(target);
    let text = std::fs::read_to_string(&file).ok()?;
    let _ = std::fs::remove_file(file);
    let (x, y) = text.split_once(',')?;
    Some(Position { x: x.trim().parse().ok()?, y: y.trim().parse().ok()? })
}
