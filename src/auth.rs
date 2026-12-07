use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

const MISSING_CLI_MESSAGE: &str = "githubg requires the GitHub CLI to be installed and authenticated. Run `gh auth login`, then start githubg again.";
const EMPTY_TOKEN_MESSAGE: &str = "GitHub CLI did not return an auth token.";

pub fn read_github_token() -> Result<String, String> {
    let program = github_cli_program();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let output = Command::new(program).args(["auth", "token"]).output();
        let _ = sender.send(output);
    });
    let output = receiver
        .recv_timeout(Duration::from_secs(10))
        .map_err(|_| MISSING_CLI_MESSAGE.to_string())?
        .map_err(|_| MISSING_CLI_MESSAGE.to_string())?;
    if !output.status.success() {
        return Err(MISSING_CLI_MESSAGE.to_string());
    }
    let token = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if token.is_empty() {
        Err(EMPTY_TOKEN_MESSAGE.to_string())
    } else {
        Ok(token)
    }
}

fn github_cli_program() -> PathBuf {
    resolve_github_cli(
        std::env::var_os("PATH").as_deref(),
        std::env::var_os("HOME").as_deref().map(Path::new),
        |candidate| candidate.is_file(),
    )
    .unwrap_or_else(|| PathBuf::from("gh"))
}

fn resolve_github_cli(
    path_variable: Option<&OsStr>,
    home: Option<&Path>,
    path_exists: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    if let Some(path_variable) = path_variable {
        for directory in std::env::split_paths(path_variable) {
            let candidate = directory.join("gh");
            if path_exists(&candidate) {
                return Some(candidate);
            }
        }
    }
    fallback_github_cli_paths(home)
        .into_iter()
        .find(|candidate| path_exists(candidate))
}

fn fallback_github_cli_paths(home: Option<&Path>) -> Vec<PathBuf> {
    let mut candidates = vec![
        PathBuf::from("/opt/homebrew/bin/gh"),
        PathBuf::from("/usr/local/bin/gh"),
    ];
    if let Some(home) = home {
        candidates.push(home.join(".local/bin/gh"));
    }
    candidates
}

pub fn show_startup_failure(message: &str) {
    let _ = rfd::MessageDialog::new()
        .set_title("githubg startup failed")
        .set_description(message)
        .set_level(rfd::MessageLevel::Error)
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn existing<'a>(paths: &'a [&'a str]) -> impl Fn(&Path) -> bool + 'a {
        move |candidate| paths.iter().any(|path| Path::new(path) == candidate)
    }

    #[test]
    fn path_entry_wins_over_homebrew() {
        let resolved = resolve_github_cli(
            Some(OsStr::new("/usr/bin:/custom/bin")),
            Some(Path::new("/Users/person")),
            existing(&["/opt/homebrew/bin/gh", "/custom/bin/gh"]),
        );
        assert_eq!(resolved, Some(PathBuf::from("/custom/bin/gh")));
    }

    #[test]
    fn dock_path_uses_homebrew_github_cli() {
        let resolved = resolve_github_cli(
            Some(OsStr::new("/usr/bin:/bin:/usr/sbin:/sbin")),
            Some(Path::new("/Users/person")),
            existing(&["/opt/homebrew/bin/gh"]),
        );
        assert_eq!(resolved, Some(PathBuf::from("/opt/homebrew/bin/gh")));
    }

    #[test]
    fn intel_homebrew_follows_apple_silicon_homebrew() {
        let resolved = resolve_github_cli(
            Some(OsStr::new("/usr/bin:/bin")),
            Some(Path::new("/Users/person")),
            existing(&["/usr/local/bin/gh"]),
        );
        assert_eq!(resolved, Some(PathBuf::from("/usr/local/bin/gh")));
    }

    #[test]
    fn local_bin_follows_homebrew_locations() {
        let resolved = resolve_github_cli(
            None,
            Some(Path::new("/Users/person")),
            existing(&["/Users/person/.local/bin/gh"]),
        );
        assert_eq!(resolved, Some(PathBuf::from("/Users/person/.local/bin/gh")));
    }

    #[test]
    fn missing_github_cli_stays_unresolved() {
        let resolved = resolve_github_cli(
            Some(OsStr::new("/usr/bin:/bin")),
            Some(Path::new("/Users/person")),
            existing(&[]),
        );
        assert_eq!(resolved, None);
    }
}
