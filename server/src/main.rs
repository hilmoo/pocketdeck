#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_data;
mod autostart;
mod button_state;
mod config_editor;
mod config_reload;
mod deck;
mod discovery;
mod error_dialog;
mod grid_rect;
mod icon_library;
mod logging;
mod mirror;
mod notice;
mod pairing;
mod phone_link;
mod single_instance;
mod tls;
mod tray;
mod widgets;

use std::{
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{Arc, OnceLock},
};

use anyhow::Context;
use tokio::sync::{broadcast, watch, Notify};

const NOTICE_BACKLOG: usize = 16;
const DEFAULT_CONFIG_FILE: &str = "pocketdeck.toml";
const EXAMPLE_CONFIG: &str = include_str!("../../config/example.toml");

fn main() -> ExitCode {
    let _log_guard = logging::init();
    let Some(_instance) = single_instance::acquire() else {
        error_dialog::show("PocketDeck is already running. Look for its icon in the system tray.");
        return ExitCode::FAILURE;
    };
    let config_path = match resolve_config_path() {
        Ok(path) => path,
        Err(err) => return fail(&err),
    };
    let quit = Arc::new(Notify::new());
    let settings_url = Arc::new(OnceLock::new());
    let pairing = Arc::new(pairing::Pairing::load_default());
    tls::install_crypto_provider();
    let identity = match tls::Identity::load_or_create() {
        Ok(identity) => Arc::new(identity),
        Err(err) => return fail(&err),
    };
    let tray_handle = tray::TrayHandle::for_current_thread();
    let server = std::thread::spawn({
        let (config_path, quit, settings_url, pairing, identity) =
            (config_path.clone(), quit.clone(), settings_url.clone(), pairing.clone(), identity.clone());
        move || {
            let result = run_server(&config_path, quit, &settings_url, pairing, &identity);
            tray_handle.close();
            result
        }
    });
    let tray_result = tray::run(tray::TrayActions { config_path, quit: quit.clone(), settings_url, pairing, identity });
    quit.notify_one();
    let server_result = server.join().unwrap_or_else(|_| Err(anyhow::anyhow!("server thread panicked")));
    match tray_result.and(server_result) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => fail(&err),
    }
}

fn fail(err: &anyhow::Error) -> ExitCode {
    tracing::error!("{err:#}");
    error_dialog::show(&format!("PocketDeck stopped: {err:#}"));
    ExitCode::FAILURE
}

fn resolve_config_path() -> anyhow::Result<PathBuf> {
    match std::env::args_os().nth(1).map(PathBuf::from) {
        Some(requested) => {
            std::path::absolute(&requested).with_context(|| format!("resolving {}", requested.display()))
        }
        None => seed_default_config(&app_data::dir().join(DEFAULT_CONFIG_FILE)),
    }
}

fn seed_default_config(path: &Path) -> anyhow::Result<PathBuf> {
    if !path.exists() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
        }
        std::fs::write(path, EXAMPLE_CONFIG).with_context(|| format!("writing {}", path.display()))?;
    }
    Ok(path.to_path_buf())
}

fn run_server(
    config_path: &Path,
    quit: Arc<Notify>,
    settings_url: &OnceLock<String>,
    pairing: Arc<pairing::Pairing>,
    identity: &tls::Identity,
) -> anyhow::Result<()> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("starting async runtime")?
        .block_on(async {
            let (deck, settings) = deck::Deck::load(config_path, None)
                .with_context(|| format!("loading {}", config_path.display()))?;
            let (deck_tx, deck_rx) = watch::channel(Arc::new(deck));
            let (notices, _) = broadcast::channel(NOTICE_BACKLOG);
            config_reload::spawn(config_path.to_path_buf(), deck_tx, notices.clone())?;
            let url = config_editor::start(config_path.to_path_buf()).await?;
            let _ = settings_url.set(url);
            let _advertisement = discovery::advertise(&settings)
                .inspect_err(|err| tracing::warn!("mDNS discovery unavailable: {err:#}"))
                .ok();
            let mirrors = mirror::Mirrors::new(mirror::Preset::all(), settings.virtual_display.clone());
            phone_link::serve(phone_link::Hub { deck: deck_rx, notices, mirrors, pairing }, settings, quit, identity).await
        })
}
