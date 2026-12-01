use std::{
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use anyhow::{anyhow, bail, Context};

const ATTACH_CLASS: &str = "app.pocketdeck.agent.Attach";
const AGENT_JAR_NAME: &str = "pocketdeck-agent.jar";
const BUNDLED_AGENT_JAR: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pocketdeck-agent.jar"));
const ATTACH_TIMEOUT: Duration = Duration::from_secs(20);
const EXIT_POLL_INTERVAL: Duration = Duration::from_millis(50);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Loads the agent into the running Metrolist process (or updates it if already loaded) so its miniplayer renders at `scale`; 1.0 turns scaling off.
/// Blocks for up to `ATTACH_TIMEOUT`. Needs a JDK `java` (JAVA_HOME or PATH) and the agent jar next to the server or in `%LOCALAPPDATA%\PocketDeck\agent`.
pub fn set_miniplayer_scale(process_id: u32, scale: f32) -> anyhow::Result<()> {
    let jar = locate_agent_jar()?;
    let mut child = attach_command(&java_executable(), &jar, process_id, scale)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .context("starting java to attach the agent (is a JDK installed and on PATH or JAVA_HOME?)")?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() > ATTACH_TIMEOUT {
            let _ = child.kill();
            bail!("attaching the agent timed out");
        }
        std::thread::sleep(EXIT_POLL_INTERVAL);
    };
    if status.success() {
        return Ok(());
    }
    let mut stderr = String::new();
    if let Some(mut pipe) = child.stderr.take() {
        let _ = pipe.read_to_string(&mut stderr);
    }
    Err(anyhow!("attaching the agent failed: {}", stderr.lines().next().unwrap_or("no error output")))
}

/// Remembers which Metrolist process the agent was switched on for, so it is attached once and switched off again when mirroring ends.
#[derive(Default)]
pub struct ScaleSession {
    scaled_process: Option<u32>,
    failed_process: Option<u32>,
}

impl ScaleSession {
    pub fn ensure_scaled(&mut self, process_id: u32, scale: f32) {
        if self.scaled_process == Some(process_id) || self.failed_process == Some(process_id) {
            return;
        }
        match set_miniplayer_scale(process_id, scale) {
            Ok(()) => self.scaled_process = Some(process_id),
            Err(err) => {
                tracing::warn!("sharper miniplayer unavailable: {err:#}");
                self.failed_process = Some(process_id);
            }
        }
    }

    pub fn switch_off(&mut self, process_still_running: bool) {
        let Some(process_id) = self.scaled_process.take() else { return };
        if process_still_running {
            if let Err(err) = set_miniplayer_scale(process_id, 1.0) {
                tracing::warn!("could not switch the miniplayer scale off: {err:#}");
            }
        }
    }
}

fn attach_command(java: &Path, jar: &Path, process_id: u32, scale: f32) -> Command {
    let mut command = Command::new(java);
    command
        .arg("-cp")
        .arg(jar)
        .arg(ATTACH_CLASS)
        .arg(process_id.to_string())
        .arg(jar)
        .arg(format!("scale={scale:.2}"))
        .creation_flags(CREATE_NO_WINDOW);
    command
}

fn java_executable() -> PathBuf {
    std::env::var_os("JAVA_HOME")
        .map(|home| PathBuf::from(home).join("bin").join("java.exe"))
        .filter(|path| path.exists())
        .unwrap_or_else(|| PathBuf::from("java"))
}

fn locate_agent_jar() -> anyhow::Result<PathBuf> {
    if !BUNDLED_AGENT_JAR.is_empty() {
        return unpack_bundled_jar(&crate::app_data::dir().join("agent"), BUNDLED_AGENT_JAR);
    }
    first_existing(agent_jar_candidates()).ok_or_else(|| {
        anyhow!("{AGENT_JAR_NAME} not found; this build has no bundled agent, so build agent/ and copy the jar next to the server")
    })
}

fn unpack_bundled_jar(dir: &Path, bytes: &[u8]) -> anyhow::Result<PathBuf> {
    let path = dir.join(AGENT_JAR_NAME);
    if std::fs::read(&path).is_ok_and(|existing| existing == bytes) {
        return Ok(path);
    }
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    std::fs::write(&path, bytes).with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

fn agent_jar_candidates() -> Vec<PathBuf> {
    let beside_server = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join(AGENT_JAR_NAME)));
    beside_server.into_iter().collect()
}

fn first_existing(candidates: Vec<PathBuf>) -> Option<PathBuf> {
    candidates.into_iter().find(|path| path.exists())
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::*;

    #[test]
    fn attach_command_passes_pid_jar_and_scale() {
        let command = attach_command(Path::new("java"), Path::new(r"C:\a\agent.jar"), 4242, 2.0);
        let args: Vec<OsString> = command.get_args().map(OsString::from).collect();
        let expected: Vec<OsString> = ["-cp", r"C:\a\agent.jar", ATTACH_CLASS, "4242", r"C:\a\agent.jar", "scale=2.00"]
            .iter()
            .map(OsString::from)
            .collect();
        assert_eq!(args, expected);
    }

    #[test]
    fn the_bundled_jar_is_unpacked_and_refreshed_when_it_differs() {
        let dir = std::env::temp_dir().join(format!("pocketdeck-agent-{}", crate::pairing::random_hex(6).unwrap()));
        let path = unpack_bundled_jar(&dir, b"one").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"one");
        assert_eq!(unpack_bundled_jar(&dir, b"two").unwrap(), path);
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn picks_the_first_candidate_that_exists() {
        let existing = std::env::current_exe().unwrap();
        let missing = PathBuf::from(r"C:\definitely\not\here.jar");
        assert_eq!(first_existing(vec![missing.clone(), existing.clone()]), Some(existing));
        assert_eq!(first_existing(vec![missing]), None);
    }
}
