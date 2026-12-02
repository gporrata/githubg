use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

const MISSING_CLI_MESSAGE: &str = "githubg requires the GitHub CLI to be installed and authenticated. Run `gh auth login`, then start githubg again.";
const EMPTY_TOKEN_MESSAGE: &str = "GitHub CLI did not return an auth token.";

pub fn read_github_token() -> Result<String, String> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let output = Command::new("gh").args(["auth", "token"]).output();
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

pub fn show_startup_failure(message: &str) {
    let _ = rfd::MessageDialog::new()
        .set_title("githubg startup failed")
        .set_description(message)
        .set_level(rfd::MessageLevel::Error)
        .show();
}
