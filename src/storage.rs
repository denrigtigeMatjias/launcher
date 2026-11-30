//! Where the library lives on disk, and loading/saving it.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::model::Settings;

/// Folder for the settings, the repo list, your scripts, and the repos the
/// launcher has fetched.
///
/// Windows: `%APPDATA%\GameLauncher`. Elsewhere: `~/.config/gamelauncher`.
/// `GAMELAUNCHER_HOME` overrides both (handy for a portable setup).
pub fn data_dir() -> PathBuf {
    let dir = if let Some(p) = std::env::var_os("GAMELAUNCHER_HOME") {
        PathBuf::from(p)
    } else if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(home)
            .join("GameLauncher")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".config"))
            .join("gamelauncher")
    };
    let _ = fs::create_dir_all(&dir);
    dir
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

/// The file the launcher kept its games in, before there was one game.
fn old_library_path() -> PathBuf {
    data_dir().join("library.json")
}

pub fn load_from(path: &Path) -> Result<Settings> {
    if !path.exists() {
        return Ok(Settings::default());
    }
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

/// Writes to a temp file and renames it, so a crash never leaves half a file.
pub fn save_to(settings: &Settings, path: &Path) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(serde_json::to_string_pretty(settings)?.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path).with_context(|| format!("saving {}", path.display()))?;
    Ok(())
}

/// The settings, or what can be made of an older `library.json`.
pub fn load() -> Result<Settings> {
    let path = settings_path();
    if path.exists() {
        return load_from(&path);
    }
    let old = old_library_path();
    if !old.exists() {
        return Ok(Settings::default());
    }
    let text = fs::read_to_string(&old).with_context(|| format!("reading {}", old.display()))?;
    let library: crate::model::OldLibrary =
        serde_json::from_str(&text).with_context(|| format!("parsing {}", old.display()))?;
    let settings = library.into_settings();
    // keep library.json where it is: nothing reads it now, and it is the only
    // copy of what was there before.
    save_to(&settings, &path)?;
    Ok(settings)
}

pub fn save(settings: &Settings) -> Result<()> {
    save_to(settings, &settings_path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let settings = Settings {
            game_dir: r"C:\Games\G".into(),
            last_repo: "victory-nvidia".into(),
            ..Default::default()
        };
        save_to(&settings, &path).unwrap();
        assert_eq!(load_from(&path).unwrap(), settings);
        assert_eq!(load_from(&dir.path().join("missing.json")).unwrap(), Settings::default());
    }

    /// An old library in the settings folder is read once and written on as
    /// settings.json, so nobody has to find their folder again.
    #[test]
    fn an_old_library_is_taken_over() {
        let dir = tempfile::tempdir().unwrap();
        // SAFETY: tests touching GAMELAUNCHER_HOME only run here.
        unsafe { std::env::set_var("GAMELAUNCHER_HOME", dir.path()) };
        let old = r#"{"version":1,"games":[{"name":"G","game_dir":"D:\\Games\\G","last_repo":"victory"}]}"#;
        fs::write(dir.path().join("library.json"), old).unwrap();

        let settings = load().unwrap();
        assert_eq!(settings.game_dir, r"D:\Games\G");
        assert_eq!(settings.last_repo, "victory");
        assert!(dir.path().join("settings.json").is_file());
        assert!(dir.path().join("library.json").is_file(), "the old file is left alone");
    }
}
