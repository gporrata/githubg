use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::model::{
    normalize_poll_interval, JiraConnection, MergeMethod, MergedPullRequestRecord, ThemeId,
    DEFAULT_POLL_INTERVAL_MS,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedState {
    #[serde(default = "default_theme")]
    theme: ThemeId,
    #[serde(default = "default_poll_interval")]
    poll_interval_ms: u64,
    #[serde(default)]
    jira_connection: Option<JiraConnection>,
    #[serde(default)]
    merge_methods: BTreeMap<String, MergeMethod>,
    #[serde(default)]
    merged_pull_requests: BTreeMap<String, MergedPullRequestRecord>,
}

fn default_poll_interval() -> u64 {
    DEFAULT_POLL_INTERVAL_MS
}

fn default_theme() -> ThemeId {
    ThemeId::System
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            theme: ThemeId::System,
            poll_interval_ms: DEFAULT_POLL_INTERVAL_MS,
            jira_connection: None,
            merge_methods: BTreeMap::new(),
            merged_pull_requests: BTreeMap::new(),
        }
    }
}

pub struct LocalStore {
    path: PathBuf,
    state: Mutex<PersistedState>,
}

impl LocalStore {
    pub fn open() -> Result<Self, String> {
        let directory = config_directory()
            .ok_or_else(|| "githubg could not find a config directory.".to_string())?;
        fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
        Self::open_at(directory.join("githubg.json"))
    }

    pub fn open_at(path: PathBuf) -> Result<Self, String> {
        let state = read_state(&path);
        Ok(Self {
            path,
            state: Mutex::new(state),
        })
    }

    pub fn theme(&self) -> ThemeId {
        self.state.lock().expect("store").theme
    }

    pub fn set_theme(&self, theme: ThemeId) {
        let mut state = self.state.lock().expect("store");
        state.theme = theme;
        let _ = write_state(&self.path, &state);
    }

    pub fn poll_interval_ms(&self) -> u64 {
        normalize_poll_interval(self.state.lock().expect("store").poll_interval_ms)
    }

    pub fn jira_connection(&self) -> Option<JiraConnection> {
        self.state.lock().expect("store").jira_connection.clone()
    }

    pub fn set_jira_connection(&self, connection: JiraConnection) {
        let mut state = self.state.lock().expect("store");
        state.jira_connection = Some(connection);
        let _ = write_state(&self.path, &state);
    }

    pub fn clear_jira_connection(&self) {
        let mut state = self.state.lock().expect("store");
        state.jira_connection = None;
        let _ = write_state(&self.path, &state);
    }

    pub fn merge_method(&self, pull_request_id: &str) -> MergeMethod {
        self.state
            .lock()
            .expect("store")
            .merge_methods
            .get(pull_request_id)
            .copied()
            .unwrap_or(MergeMethod::Squash)
    }

    pub fn set_merge_method(&self, pull_request_id: &str, merge_method: MergeMethod) {
        let mut state = self.state.lock().expect("store");
        state
            .merge_methods
            .insert(pull_request_id.to_string(), merge_method);
        let _ = write_state(&self.path, &state);
    }

    pub fn merged_records(&self) -> BTreeMap<String, MergedPullRequestRecord> {
        self.state
            .lock()
            .expect("store")
            .merged_pull_requests
            .clone()
    }

    pub fn record_merge(&self, pull_request_id: &str, record: MergedPullRequestRecord) {
        let mut state = self.state.lock().expect("store");
        state
            .merged_pull_requests
            .insert(pull_request_id.to_string(), record);
        let _ = write_state(&self.path, &state);
    }

    pub fn mark_workflow_completed(&self, pull_request_id: &str, completed_at: String) {
        let mut state = self.state.lock().expect("store");
        if let Some(record) = state.merged_pull_requests.get_mut(pull_request_id) {
            record.workflow_completed_at = Some(completed_at);
        }
        let _ = write_state(&self.path, &state);
    }
}

pub fn config_directory() -> Option<PathBuf> {
    ProjectDirs::from("dev", "githubg", "githubg")
        .map(|directories| directories.config_dir().to_path_buf())
}

fn read_state(path: &Path) -> PersistedState {
    let Ok(bytes) = fs::read(path) else {
        return PersistedState::default();
    };
    let mut state = serde_json::from_slice::<PersistedState>(&bytes).unwrap_or_default();
    state.poll_interval_ms = normalize_poll_interval(state.poll_interval_ms);
    state
}

fn write_state(path: &Path, state: &PersistedState) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(state).map_err(|error| error.to_string())?;
    fs::write(path, bytes).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_poll_interval_below_the_minimum_reads_as_the_default() {
        let path =
            std::env::temp_dir().join(format!("githubg-store-{}-poll.json", std::process::id()));
        fs::write(&path, r#"{"theme":"dark","pollIntervalMs":1000}"#).unwrap();
        let store = LocalStore::open_at(path.clone()).unwrap();
        assert_eq!(store.poll_interval_ms(), DEFAULT_POLL_INTERVAL_MS);
        assert_eq!(store.theme(), ThemeId::Dark);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn merge_method_defaults_to_squash_and_round_trips() {
        let path =
            std::env::temp_dir().join(format!("githubg-store-{}-merge.json", std::process::id()));
        let _ = fs::remove_file(&path);
        let store = LocalStore::open_at(path.clone()).unwrap();
        assert_eq!(store.merge_method("pr"), MergeMethod::Squash);
        store.set_merge_method("pr", MergeMethod::Rebase);
        let reloaded = LocalStore::open_at(path.clone()).unwrap();
        assert_eq!(reloaded.merge_method("pr"), MergeMethod::Rebase);
        let _ = fs::remove_file(path);
    }
}
