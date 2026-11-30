// No console window when started from Explorer in release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod fetch;
mod icons;
mod launch;
mod model;
mod repos;
mod storage;
mod ui;

use std::process::ExitCode;

const USAGE: &str = "\
Launcher: start your game with any repo from the repo list.

Usage:
  gamelauncher                          open the window
  gamelauncher list                     list the repos, and the game folder
  gamelauncher run [repo-id]            launch (the repo last used if none given)
  gamelauncher update [repo-id]         re-download repos (all of them if none given)";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return match ui::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => fail(format!("Could not open the window: {e}")),
        };
    }
    attach_console();
    match cli(&args) {
        Ok(code) => code,
        Err(e) => fail(format!("{e:#}")),
    }
}

fn fail(msg: String) -> ExitCode {
    eprintln!("{msg}");
    ExitCode::FAILURE
}

fn cli(args: &[String]) -> anyhow::Result<ExitCode> {
    match args[0].as_str() {
        "list" => {
            let settings = storage::load()?;
            let repos = repos::load().0;
            let dir = settings.game_dir.trim();
            println!("Game folder: {}", if dir.is_empty() { "not set yet" } else { dir });
            for repo in &repos {
                let last = if settings.was_last(&repo.id) { "  (last played)" } else { "" };
                println!("  - {} [{}]{last}", repo.name, repo.id);
            }
            Ok(ExitCode::SUCCESS)
        }
        "run" => {
            let mut settings = storage::load()?;
            let repos = repos::load().0;
            let wanted = match args.get(1) {
                Some(id) => id.as_str(),
                None if !settings.last_repo.is_empty() => &settings.last_repo,
                None => anyhow::bail!("Nothing played yet. Name a repo: gamelauncher run <repo-id>"),
            };
            let repo = repos
                .iter()
                .find(|r| r.id == wanted)
                .ok_or_else(|| anyhow::anyhow!("No repo with id '{wanted}'. Try: gamelauncher list"))?;

            fetch::ensure(repo, false, &|line| println!("{line}"))?;
            let (tx, rx) = std::sync::mpsc::channel();
            launch::launch(&settings.game_dir, repo, true, move |code| {
                let _ = tx.send(code);
            })?;
            // remember it the way the window does
            if settings.last_repo != repo.id {
                settings.last_repo = repo.id.clone();
                let _ = storage::save(&settings);
            }
            Ok(ExitCode::from(rx.recv()?.unwrap_or(0).clamp(0, 255) as u8))
        }
        "update" => {
            let repos = repos::load().0;
            let wanted = args.get(1);
            let picked: Vec<&repos::Repo> =
                repos.iter().filter(|r| wanted.is_none_or(|w| r.id == *w)).collect();
            if picked.is_empty() {
                anyhow::bail!("No repo with id '{}'", wanted.map(String::as_str).unwrap_or(""));
            }
            // entries that share a url share a clone, so fetch it once
            let mut done = std::collections::HashSet::new();
            for repo in picked {
                if !done.insert(repo.url.trim()) {
                    println!("{} shares that clone", repo.name);
                    continue;
                }
                fetch::ensure(repo, true, &|line| println!("{line}"))?;
                println!("{} is up to date", repo.name);
            }
            Ok(ExitCode::SUCCESS)
        }
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(ExitCode::SUCCESS)
        }
        other => anyhow::bail!("Unknown command '{other}'\n\n{USAGE}"),
    }
}

/// Release builds on Windows have no console of their own; borrow the one
/// we were started from so `list` and errors are visible in a terminal.
#[cfg(windows)]
fn attach_console() {
    unsafe extern "system" {
        fn AttachConsole(pid: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_console() {}
