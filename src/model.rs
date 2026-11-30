//! What the launcher remembers: the game's folder, and the repo last used to
//! start it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    /// Where the game is installed. Every repo starts it from here.
    pub game_dir: String,
    /// The repo it was last started with, so the card can be marked.
    pub last_repo: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { version: 2, game_dir: String::new(), last_repo: String::new() }
    }
}

impl Settings {
    /// Whether `repo_id` is the one the game was last started with.
    pub fn was_last(&self, repo_id: &str) -> bool {
        !self.last_repo.is_empty() && self.last_repo == repo_id
    }
}

/// A `library.json` from the versions that held a list of games, each with
/// its own folder (and before that, profiles).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct OldLibrary {
    games: Vec<OldGame>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct OldGame {
    game_dir: String,
    last_repo: String,
    profiles: Vec<OldProfile>,
    default_profile: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct OldProfile {
    name: String,
    repo_id: String,
    game_dir: String,
}

impl OldLibrary {
    /// The first game that knew where it was installed becomes the settings:
    /// there is one game now, so there is nothing to choose between.
    pub fn into_settings(self) -> Settings {
        let mut settings = Settings::default();
        for game in self.games {
            // a game of its own, or one that still held profiles
            let dir = if !game.game_dir.trim().is_empty() {
                game.game_dir
            } else {
                game.profiles
                    .iter()
                    .find(|p| !p.game_dir.trim().is_empty())
                    .map(|p| p.game_dir.clone())
                    .unwrap_or_default()
            };
            let repo = if !game.last_repo.trim().is_empty() {
                game.last_repo
            } else {
                game.profiles
                    .iter()
                    .find(|p| p.name == game.default_profile)
                    .or_else(|| game.profiles.first())
                    .map(|p| p.repo_id.clone())
                    .unwrap_or_default()
            };
            if settings.game_dir.trim().is_empty() {
                settings.game_dir = dir;
            }
            if settings.last_repo.trim().is_empty() {
                settings.last_repo = repo;
            }
        }
        settings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_of_games_becomes_one_folder() {
        let old = r#"{"version":1,"games":[
            {"name":"G","game_dir":"D:\\Games\\G","last_repo":"victory-nvidia"},
            {"name":"H","game_dir":"D:\\Games\\H","last_repo":"victory"}]}"#;
        let settings = serde_json::from_str::<OldLibrary>(old).unwrap().into_settings();
        assert_eq!(settings.game_dir, r"D:\Games\G");
        assert_eq!(settings.last_repo, "victory-nvidia");
    }

    /// Two versions back: a game held profiles, not a folder of its own.
    #[test]
    fn profiles_become_one_folder_too() {
        let old = r#"{"version":1,"games":[{"name":"G","default_profile":"Modded","profiles":[
            {"name":"Vanilla","repo_id":"a","game_dir":"D:\\Games\\G"},
            {"name":"Modded","repo_id":"b","game_dir":"D:\\Games\\G"}]}]}"#;
        let settings = serde_json::from_str::<OldLibrary>(old).unwrap().into_settings();
        assert_eq!(settings.game_dir, r"D:\Games\G");
        assert_eq!(settings.last_repo, "b");
    }

    #[test]
    fn unknown_and_missing_fields_are_tolerated() {
        let s: Settings = serde_json::from_str(r#"{"game_dir":"D:\\x","future":1}"#).unwrap();
        assert_eq!(s.game_dir, r"D:\x");
        assert!(!s.was_last(""));
    }
}
