use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anyhow::anyhow;
use notify::{RecursiveMode, Watcher};
use tokio::sync::{broadcast, mpsc, watch};

use crate::{deck::Deck, notice::Notice};

const SETTLE_DELAY: Duration = Duration::from_millis(250);

pub fn spawn(
    config_path: PathBuf,
    deck: watch::Sender<Arc<Deck>>,
    notices: broadcast::Sender<Notice>,
) -> anyhow::Result<()> {
    let file_name = config_path
        .file_name()
        .ok_or_else(|| anyhow!("config path has no file name"))?
        .to_owned();
    let watch_dir = config_path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let (changed_tx, mut changed_rx) = mpsc::unbounded_channel();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let Ok(event) = event else { return };
        if event.paths.iter().any(|p| p.file_name() == Some(file_name.as_os_str())) {
            let _ = changed_tx.send(());
        }
    })?;
    watcher.watch(&watch_dir, RecursiveMode::NonRecursive)?;
    tokio::spawn(async move {
        let _keep_watching = watcher;
        while changed_rx.recv().await.is_some() {
            tokio::time::sleep(SETTLE_DELAY).await;
            while changed_rx.try_recv().is_ok() {}
            reload(&config_path, &deck, &notices);
        }
    });
    Ok(())
}

fn reload(path: &Path, deck: &watch::Sender<Arc<Deck>>, notices: &broadcast::Sender<Notice>) {
    let previous = deck.borrow().clone();
    let notice = match Deck::load(path, Some(&previous)) {
        Ok((new_deck, _)) => {
            deck.send_replace(Arc::new(new_deck));
            tracing::info!("config reloaded");
            Notice::info("Config reloaded")
        }
        Err(err) => {
            tracing::warn!("config not applied: {err:#}");
            Notice::error(format!("Config not applied: {err:#}"))
        }
    };
    let _ = notices.send(notice);
}
