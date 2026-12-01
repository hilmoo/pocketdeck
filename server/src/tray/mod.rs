mod icon;

use std::{
    path::PathBuf,
    process::Command,
    sync::{Arc, OnceLock},
};

use anyhow::Context;
use tokio::sync::Notify;
use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        System::{
            Com::{CoInitializeEx, COINIT_APARTMENTTHREADED},
            Threading::GetCurrentThreadId,
        },
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                DispatchMessageW, GetMessageW, PeekMessageW, PostThreadMessageW, TranslateMessage, MSG, PM_NOREMOVE,
                SW_SHOWNORMAL, WM_QUIT, WM_USER,
            },
        },
    },
};

const SHELL_EXECUTE_SUCCESS_THRESHOLD: isize = 32;

use crate::{autostart, error_dialog, logging, pairing::Pairing, tls::Identity};

pub struct TrayActions {
    pub config_path: PathBuf,
    pub quit: Arc<Notify>,
    pub settings_url: Arc<OnceLock<String>>,
    pub pairing: Arc<Pairing>,
    pub identity: Arc<Identity>,
}

/// Lets another thread end the tray's message loop.
#[derive(Clone, Copy)]
pub struct TrayHandle {
    thread_id: u32,
}

impl TrayHandle {
    /// Creates the calling thread's message queue so that closing from another thread can never race the first message loop.
    pub fn for_current_thread() -> Self {
        unsafe {
            let mut message = MSG::default();
            let _ = PeekMessageW(&mut message, None, WM_USER, WM_USER, PM_NOREMOVE);
            Self { thread_id: GetCurrentThreadId() }
        }
    }

    pub fn close(self) {
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_QUIT, Default::default(), Default::default());
        }
    }
}

pub fn run(actions: TrayActions) -> anyhow::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let open_settings = MenuItem::new("Open settings", true, None);
    let pair_phone = MenuItem::new("Pair a phone…", true, None);
    let forget_phones = MenuItem::new("Forget all paired phones", true, None);
    let open_config = MenuItem::new("Open config file", true, None);
    let open_logs = MenuItem::new("Open logs folder", true, None);
    let start_with_windows = CheckMenuItem::new("Start with Windows", true, autostart::is_enabled(), None);
    let quit = MenuItem::new("Quit PocketDeck", true, None);
    let menu = Menu::new();
    menu.append_items(&[&open_settings, &pair_phone, &forget_phones, &open_config, &open_logs, &start_with_windows, &PredefinedMenuItem::separator(), &quit])
        .context("building tray menu")?;
    let _tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("PocketDeck")
        .with_icon(icon::build()?)
        .build()
        .context("creating tray icon")?;

    let settings_url = actions.settings_url.clone();
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            launch_settings(&settings_url);
        }
    }));
    let ids = MenuIds {
        open_settings: open_settings.id().clone(),
        pair_phone: pair_phone.id().clone(),
        forget_phones: forget_phones.id().clone(),
        open_config: open_config.id().clone(),
        open_logs: open_logs.id().clone(),
        start_with_windows: start_with_windows.id().clone(),
        quit: quit.id().clone(),
    };
    let autostart_on = std::sync::atomic::AtomicBool::new(autostart::is_enabled());
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if event.id == ids.open_settings {
            launch_settings(&actions.settings_url);
        } else if event.id == ids.pair_phone {
            show_pairing_code(&actions.pairing, &actions.identity);
        } else if event.id == ids.forget_phones {
            confirm_forgotten_phones(&actions.pairing);
        } else if event.id == ids.open_config {
            let _ = Command::new("notepad").arg(&actions.config_path).spawn();
        } else if event.id == ids.open_logs {
            let _ = Command::new("explorer").arg(logging::logs_dir()).spawn();
        } else if event.id == ids.start_with_windows {
            let enabled = !autostart_on.fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
            if let Err(err) = autostart::set_enabled(enabled, &actions.config_path) {
                tracing::warn!("changing autostart failed: {err:#}");
                autostart_on.store(!enabled, std::sync::atomic::Ordering::Relaxed);
            }
        } else if event.id == ids.quit {
            actions.quit.notify_one();
        }
    })));
    pump_messages();
    Ok(())
}

struct MenuIds {
    open_settings: tray_icon::menu::MenuId,
    pair_phone: tray_icon::menu::MenuId,
    forget_phones: tray_icon::menu::MenuId,
    open_config: tray_icon::menu::MenuId,
    open_logs: tray_icon::menu::MenuId,
    start_with_windows: tray_icon::menu::MenuId,
    quit: tray_icon::menu::MenuId,
}

fn show_pairing_code(pairing: &Arc<Pairing>, identity: &Identity) {
    match pairing.start_pairing() {
        Ok(code) => {
            let text = format!(
                "On your phone, open PocketDeck and enter this code:\n\n{} {}\n\nIt works once and expires in {} minutes.

The phone shows this PC's fingerprint. It must read:
{}",
                &code.digits[..3],
                &code.digits[3..],
                code.lifetime.as_secs() / 60,
                identity.short_fingerprint()
            );
            std::thread::spawn(move || error_dialog::info(&text));
        }
        Err(err) => tracing::warn!("could not create a pairing code: {err:#}"),
    }
}

fn confirm_forgotten_phones(pairing: &Arc<Pairing>) {
    let count = pairing.paired_phone_count();
    pairing.forget_all_phones();
    std::thread::spawn(move || error_dialog::info(&format!("Forgot {count} paired phone(s). They need a new code to connect.")));
}

fn launch_settings(url: &OnceLock<String>) {
    match url.get() {
        Some(url) => open_in_browser(url),
        None => tracing::warn!("settings page is not ready yet"),
    }
}

fn open_in_browser(url: &str) {
    let wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let result = unsafe { ShellExecuteW(None, w!("open"), PCWSTR(wide.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if result.0 as isize <= SHELL_EXECUTE_SUCCESS_THRESHOLD {
        tracing::warn!("could not open the settings page (ShellExecute code {})", result.0 as isize);
    }
}

fn pump_messages() {
    unsafe {
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}
