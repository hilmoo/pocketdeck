use std::{
    iter::once,
    path::{Path, PathBuf},
};

use anyhow::{anyhow, Context};
use windows::{
    core::{Interface, PCWSTR},
    Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER},
    Win32::UI::Shell::{IShellLinkW, ShellLink},
};

const SHORTCUT_NAME: &str = "PocketDeck.lnk";

pub fn is_enabled() -> bool {
    shortcut_path().is_ok_and(|path| path.exists())
}

pub fn set_enabled(enabled: bool, config_path: &Path) -> anyhow::Result<()> {
    let shortcut = shortcut_path()?;
    if !enabled {
        return match std::fs::remove_file(&shortcut) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err).context("removing startup shortcut"),
            _ => Ok(()),
        };
    }
    let exe = std::env::current_exe().context("locating PocketDeck executable")?;
    let working_dir = config_path.parent().ok_or_else(|| anyhow!("config path has no folder"))?;
    create_shortcut(&shortcut, &exe, &quoted(config_path), working_dir)
}

fn shortcut_path() -> anyhow::Result<PathBuf> {
    let appdata = std::env::var_os("APPDATA").ok_or_else(|| anyhow!("APPDATA is not set"))?;
    Ok(PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Startup")
        .join(SHORTCUT_NAME))
}

fn quoted(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    text.as_ref().encode_wide().chain(once(0)).collect()
}

fn create_shortcut(link_path: &Path, target: &Path, arguments: &str, working_dir: &Path) -> anyhow::Result<()> {
    if let Some(folder) = link_path.parent() {
        std::fs::create_dir_all(folder).context("creating startup folder")?;
    }
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(PCWSTR(wide(target).as_ptr()))?;
        link.SetArguments(PCWSTR(wide(arguments).as_ptr()))?;
        link.SetWorkingDirectory(PCWSTR(wide(working_dir).as_ptr()))?;
        link.SetDescription(PCWSTR(wide("PocketDeck").as_ptr()))?;
        link.cast::<IPersistFile>()?.Save(PCWSTR(wide(link_path).as_ptr()), true)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

    use super::*;

    #[test]
    fn creates_a_shortcut_file() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let folder = std::env::temp_dir().join("pocketdeck-autostart-test");
        let link = folder.join("test.lnk");
        let _ = std::fs::remove_dir_all(&folder);
        create_shortcut(&link, Path::new(r"C:\Windows\notepad.exe"), "\"C:\\a b\\c.toml\"", Path::new(r"C:\Windows")).unwrap();
        assert!(link.metadata().unwrap().len() > 0);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn quotes_paths_with_spaces() {
        assert_eq!(quoted(Path::new(r"D:\my dir\a.toml")), "\"D:\\my dir\\a.toml\"");
    }
}
