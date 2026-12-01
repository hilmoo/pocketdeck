use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
};

use anyhow::Context;

use super::toml_writer;
use crate::deck::{self, ConfigProblem, DeckConfig};

pub enum SaveError {
    Conflict,
    Invalid(Vec<ConfigProblem>),
    Failed(anyhow::Error),
}

impl From<anyhow::Error> for SaveError {
    fn from(err: anyhow::Error) -> Self {
        Self::Failed(err)
    }
}

pub fn revision_of(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// The config as the editor sees it (one action list per button) plus the revision of the file it came from.
pub fn load(path: &Path) -> anyhow::Result<(DeckConfig, String)> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let text = String::from_utf8(bytes.clone()).context("config file is not valid UTF-8")?;
    let mut cfg = deck::parse_config(&text)?;
    for button in cfg.page.iter_mut().flat_map(|page| page.button.iter_mut()) {
        button.normalize();
    }
    Ok((cfg, revision_of(&bytes)))
}

/// Writes the config atomically, keeping the previous file as `.bak`; returns the new revision.
pub fn save(path: &Path, cfg: &DeckConfig, expected_revision: &str) -> Result<String, SaveError> {
    let current = match std::fs::read(path) {
        Ok(bytes) => Some(bytes),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => return Err(anyhow::Error::new(err).context("reading current config").into()),
    };
    if let Some(bytes) = &current {
        if revision_of(bytes) != expected_revision {
            return Err(SaveError::Conflict);
        }
    }
    deck::validate(cfg).map_err(SaveError::Invalid)?;
    let text = toml_writer::render(cfg);
    let temp = sibling(path, "tmp");
    std::fs::write(&temp, &text).context("writing temporary config")?;
    if current.is_some() {
        std::fs::copy(path, sibling(path, "bak")).context("keeping the previous config as .bak")?;
    }
    std::fs::rename(&temp, path).context("replacing the config file")?;
    Ok(revision_of(text.as_bytes()))
}

fn sibling(path: &Path, extension: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{extension}"));
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = "[[page]]\nid = \"p\"\n[[page.button]]\nid = \"a\"\naction = { type = \"delay\", ms = 1 }\n";

    fn temp_config(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pocketdeck-save-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pocketdeck.toml");
        std::fs::write(&path, MINIMAL).unwrap();
        path
    }

    #[test]
    fn load_normalizes_to_action_lists() {
        let path = temp_config("load");
        let (cfg, _) = load(&path).unwrap();
        assert_eq!(cfg.page[0].button[0].actions.len(), 1);
        assert!(cfg.page[0].button[0].action.is_none());
    }

    #[test]
    fn save_writes_bak_and_new_revision() {
        let path = temp_config("bak");
        let (mut cfg, revision) = load(&path).unwrap();
        cfg.page[0].title = "Renamed".into();
        let new_revision = match save(&path, &cfg, &revision) {
            Ok(revision) => revision,
            Err(_) => panic!("save failed"),
        };
        assert_ne!(new_revision, revision);
        assert_eq!(std::fs::read_to_string(sibling(&path, "bak")).unwrap(), MINIMAL);
        let (reloaded, on_disk) = load(&path).unwrap();
        assert_eq!(on_disk, new_revision);
        assert_eq!(reloaded.page[0].title, "Renamed");
        assert!(!sibling(&path, "tmp").exists());
    }

    #[test]
    fn stale_revision_is_a_conflict() {
        let path = temp_config("conflict");
        let (cfg, revision) = load(&path).unwrap();
        std::fs::write(&path, format!("{MINIMAL}\n")).unwrap();
        assert!(matches!(save(&path, &cfg, &revision), Err(SaveError::Conflict)));
    }

    #[test]
    fn invalid_config_is_refused_and_file_untouched() {
        let path = temp_config("invalid");
        let (mut cfg, revision) = load(&path).unwrap();
        cfg.page[0].columns = 0;
        assert!(matches!(save(&path, &cfg, &revision), Err(SaveError::Invalid(_))));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), MINIMAL);
    }
}
