use anyhow::anyhow;
use windows::{
    Media::Control::GlobalSystemMediaTransportControlsSessionManager,
    Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED},
};

use super::config::MediaCommand;

pub async fn run(app_id: &'static str, command: MediaCommand) -> anyhow::Result<()> {
    tokio::task::spawn_blocking(move || execute(app_id, command)).await?
}

fn execute(app_id: &str, command: MediaCommand) -> anyhow::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
    let session = manager
        .GetSessions()?
        .into_iter()
        .find(|s| s.SourceAppUserModelId().is_ok_and(|id| id.to_string() == app_id))
        .ok_or_else(|| anyhow!("no media session for {app_id}"))?;
    let accepted = match command {
        MediaCommand::PlayPause => session.TryTogglePlayPauseAsync()?.get()?,
        MediaCommand::Next => session.TrySkipNextAsync()?.get()?,
        MediaCommand::Previous => session.TrySkipPreviousAsync()?.get()?,
        MediaCommand::SeekTo(fraction) => {
            let timeline = session.GetTimelineProperties()?;
            let start = timeline.StartTime()?.Duration;
            let end = timeline.EndTime()?.Duration;
            let target = start + ((end - start) as f64 * fraction.clamp(0.0, 1.0)) as i64;
            session.TryChangePlaybackPositionAsync(target)?.get()?
        }
    };
    if !accepted {
        return Err(anyhow!("{app_id} rejected {command:?}"));
    }
    Ok(())
}
