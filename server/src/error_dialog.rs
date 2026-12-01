use windows::{
    core::{w, HSTRING},
    Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK},
};

pub fn show(text: &str) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), w!("PocketDeck"), MB_OK | MB_ICONERROR);
    }
}

pub fn info(text: &str) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), w!("PocketDeck"), MB_OK | MB_ICONINFORMATION);
    }
}
