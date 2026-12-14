mod capture;
mod config;
mod media_controls;
mod preset;
mod virtual_display;
mod window;

use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use preset::TapCommand;
use tokio::sync::watch;

const STOP_GRACE: Duration = Duration::from_secs(2);

pub use capture::Frame;
pub use config::{MirrorConfig, SETTING_RANGES};
pub use preset::{Preset, METROLIST};
pub use virtual_display::list as virtual_displays;

#[derive(Clone)]
pub enum MirrorUpdate {
    Waiting,
    Frame(Arc<Frame>),
}

pub struct Mirrors {
    by_id: Mutex<HashMap<String, Arc<Mirror>>>,
}

pub struct Subscription {
    mirror: Arc<Mirror>,
    pub updates: watch::Receiver<MirrorUpdate>,
}

struct Mirror {
    config: MirrorConfig,
    output: watch::Sender<MirrorUpdate>,
    run: Mutex<RunState>,
}

#[derive(Default)]
struct RunState {
    subscribers: usize,
    idle_epoch: u64,
    worker: Option<Worker>,
}

struct Worker {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Worker {
    fn stop_and_wait(self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.thread.join();
    }
}

impl Mirrors {
    pub fn new(configured: impl IntoIterator<Item = Preset>, virtual_display: Option<u32>) -> Self {
        window::make_process_dpi_aware();
        virtual_display::pin(virtual_display);
        virtual_display::release_now();
        for preset in configured {
            window::recover_parked(&preset.window());
        }
        Self { by_id: Mutex::default() }
    }

    pub fn subscribe(&self, mirror_id: &str, config: &MirrorConfig) -> Subscription {
        let mut by_id = lock(&self.by_id);
        let reusable = by_id
            .get(mirror_id)
            .filter(|m| m.config == *config || m.is_in_use())
            .cloned();
        let mirror = reusable.unwrap_or_else(|| {
            if let Some(stale) = by_id.remove(mirror_id) {
                stale.shut_down();
            }
            let fresh = Arc::new(Mirror::new(config.clone()));
            by_id.insert(mirror_id.to_owned(), fresh.clone());
            fresh
        });
        mirror.subscribe()
    }

    pub fn shutdown(&self) {
        for mirror in lock(&self.by_id).drain().map(|(_, m)| m) {
            mirror.shut_down();
        }
        virtual_display::release_now();
    }
}

impl Subscription {
    pub async fn tap(&self, x: f64, y: f64) -> anyhow::Result<()> {
        let preset = self.mirror.config.preset;
        match preset.command_at(x, y) {
            Some(TapCommand::Media(command)) => media_controls::run(preset.media_app_id(), command).await,
            Some(TapCommand::SetSlider(slider)) => {
                let hwnd = window::find(&preset.window()).ok_or_else(|| anyhow::anyhow!("mirrored window not found"))?;
                window::set_wheel_slider(hwnd, slider)
            }
            None => Ok(()),
        }
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        let mut run = lock(&self.mirror.run);
        run.subscribers -= 1;
        if run.subscribers > 0 {
            return;
        }
        run.idle_epoch += 1;
        let epoch = run.idle_epoch;
        drop(run);
        let mirror = self.mirror.clone();
        std::thread::spawn(move || {
            std::thread::sleep(STOP_GRACE);
            let run = lock(&mirror.run);
            if run.subscribers == 0 && run.idle_epoch == epoch {
                if let Some(worker) = &run.worker {
                    worker.stop.store(true, Ordering::Relaxed);
                }
            }
        });
    }
}

impl Mirror {
    fn new(config: MirrorConfig) -> Self {
        let (output, _) = watch::channel(MirrorUpdate::Waiting);
        Self { config, output, run: Mutex::default() }
    }

    fn is_in_use(&self) -> bool {
        lock(&self.run).subscribers > 0
    }

    fn subscribe(self: &Arc<Self>) -> Subscription {
        let mut run = lock(&self.run);
        run.idle_epoch += 1;
        let worker_alive = run.worker.as_ref().is_some_and(|w| !w.stop.load(Ordering::Relaxed));
        if !worker_alive {
            if let Some(previous) = run.worker.take() {
                previous.stop_and_wait();
            }
            run.worker = Some(self.start_worker());
        }
        run.subscribers += 1;
        Subscription { mirror: self.clone(), updates: self.output.subscribe() }
    }

    fn start_worker(&self) -> Worker {
        let stop = Arc::new(AtomicBool::new(false));
        let config = self.config.clone();
        let output = self.output.clone();
        let thread_stop = stop.clone();
        let thread = std::thread::spawn(move || run_worker(&config, &output, &thread_stop));
        Worker { stop, thread }
    }

    fn shut_down(&self) {
        if let Some(worker) = lock(&self.run).worker.take() {
            worker.stop_and_wait();
        }
    }
}

fn run_worker(config: &MirrorConfig, output: &watch::Sender<MirrorUpdate>, stop: &AtomicBool) {
    let target = config.preset.window();
    let interval = Duration::from_millis(1000 / u64::from(config.fps));
    let mut hwnd = None;
    let mut original_position = None;
    let mut previous_pixels: Option<Vec<u8>> = None;
    let _display = config.hide_on_pc.then(virtual_display::acquire);
    if config.hide_on_pc {
        if let Err(err) = virtual_display::prepare() {
            tracing::info!("not using a virtual display for the mirror window: {err:#}");
        }
    }
    while !stop.load(Ordering::Relaxed) {
        let frame_started = Instant::now();
        hwnd = hwnd.filter(|h| window::still_exists(*h)).or_else(|| {
            original_position = None;
            window::find(&target)
        });
        match hwnd {
            None => {
                previous_pixels = None;
                output.send_if_modified(|update| {
                    let changed = !matches!(update, MirrorUpdate::Waiting);
                    *update = MirrorUpdate::Waiting;
                    changed
                });
            }
            Some(h) => {
                if config.hide_on_pc && !window::is_parked(h) {
                    original_position = window::park(h, &target).or(original_position);
                }
                publish_if_changed(h, config.quality, output, &mut previous_pixels);
            }
        }
        std::thread::sleep(interval.saturating_sub(frame_started.elapsed()));
    }
    if let Some(h) = hwnd.filter(|h| window::still_exists(*h) && window::is_parked(*h)) {
        window::unpark(h, &target, original_position);
    }
}

fn publish_if_changed(
    hwnd: windows::Win32::Foundation::HWND,
    quality: u8,
    output: &watch::Sender<MirrorUpdate>,
    previous_pixels: &mut Option<Vec<u8>>,
) {
    let Ok(snapshot) = capture::snapshot(hwnd) else { return };
    if previous_pixels.as_deref() == Some(snapshot.bgra.as_slice()) {
        return;
    }
    match capture::encode(&snapshot, quality) {
        Ok(frame) => {
            output.send_replace(MirrorUpdate::Frame(Arc::new(frame)));
            *previous_pixels = Some(snapshot.bgra);
        }
        Err(err) => tracing::warn!("encoding mirror frame failed: {err:#}"),
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
