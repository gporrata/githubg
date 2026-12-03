use serde::{Deserialize, Serialize};

pub const DEFAULT_POLL_INTERVAL_MS: u64 = 120_000;
pub const MINIMUM_POLL_INTERVAL_MS: u64 = 30_000;
pub const JIRA_TICKET_STATUSES: [&str; 9] = [
    "Ready",
    "In Progress",
    "Waiting for Review",
    "Waiting for Peer Review",
    "Needs Validation",
    "In Validation",
    "Failed Validation",
    "Blocked",
    "Done",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    System,
    Light,
    Dark,
    GithubDark,
    SolarizedLight,
}

impl ThemeId {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            "github-dark" => Some(Self::GithubDark),
            "solarized-light" => Some(Self::SolarizedLight),
            _ => None,
        }
    }

    pub fn value(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
            Self::GithubDark => "github-dark",
            Self::SolarizedLight => "solarized-light",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
            Self::GithubDark => "github dark",
            Self::SolarizedLight => "solarized light",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MergeMethod {
    Squash,
    Merge,
    Rebase,
}

impl MergeMethod {
    pub fn value(self) -> &'static str {
        match self {
            Self::Squash => "SQUASH",
            Self::Merge => "MERGE",
            Self::Rebase => "REBASE",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RerunMode {
    Failed,
    All,
}

impl RerunMode {
    pub fn value(self) -> &'static str {
        match self {
            Self::Failed => "failed",
            Self::All => "all",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullRequestState {
    Open,
    Closed,
    Merged,
}

impl PullRequestState {
    pub fn parse(value: &str) -> Self {
        match value {
            "OPEN" => Self::Open,
            "MERGED" => Self::Merged,
            _ => Self::Closed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewDecision {
    Approved,
    ChangesRequested,
    ReviewRequired,
}

impl ReviewDecision {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "APPROVED" => Some(Self::Approved),
            "CHANGES_REQUESTED" => Some(Self::ChangesRequested),
            "REVIEW_REQUIRED" => Some(Self::ReviewRequired),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovedBlockReason {
    Conflicts,
    FailedChecks,
    OutOfDate,
    ActionsPending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconColor {
    Red,
    Green,
    LightBlue,
    Yellow,
    Grey,
    White,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThreadComment {
    pub id: String,
    pub url: String,
    pub body_text: String,
    pub author_login: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CommentThread {
    pub id: String,
    pub path: String,
    pub line: Option<i64>,
    pub is_resolved: bool,
    pub is_outdated: bool,
    pub comments: Vec<ThreadComment>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reviewer {
    pub id: String,
    pub login: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionRun {
    pub id: u64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PullRequestSummary {
    pub id: String,
    pub database_id: Option<i64>,
    pub repository_name: String,
    pub repository_name_with_owner: String,
    pub number: i64,
    pub title: String,
    pub url: String,
    pub state: PullRequestState,
    pub created_at: String,
    pub updated_at: String,
    pub merged_at: Option<String>,
    pub author_login: Option<String>,
    pub branch_name: String,
    pub head_sha: Option<String>,
    pub ticket_number: Option<String>,
    pub comment_count: i64,
    pub review_decision: Option<ReviewDecision>,
    pub approved: bool,
    pub has_conflicts: bool,
    pub is_behind: bool,
    pub can_update_branch: bool,
    pub can_be_merged: bool,
    pub merge_in_progress: bool,
    pub has_active_actions: bool,
    pub checks_state: Option<String>,
    pub is_draft: bool,
    pub action_runs: Vec<ActionRun>,
    pub requested_change_reviewers: Vec<Reviewer>,
    pub has_pending_review_request: bool,
    pub review_thread_count: i64,
    pub comment_threads: Vec<CommentThread>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JiraPullRequestLink {
    pub id: String,
    pub title: String,
    pub number: i64,
    pub repository_name_with_owner: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct JiraTicket {
    pub id: String,
    pub key: String,
    pub summary: String,
    pub description: String,
    pub url: String,
    pub status: String,
    pub sprint: Option<String>,
    pub points: Option<f64>,
    pub open_pull_requests: Vec<JiraPullRequestLink>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraConnection {
    pub site_url: String,
    pub email: String,
    pub api_token: String,
    pub cloud_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergedPullRequestRecord {
    pub merged_at: String,
    pub repository_name_with_owner: String,
    pub merge_commit_oid: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_completed_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SprintSummary {
    pub id: Option<i64>,
    pub name: String,
    pub state: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

pub fn normalize_poll_interval(poll_interval_ms: u64) -> u64 {
    if poll_interval_ms < MINIMUM_POLL_INTERVAL_MS {
        DEFAULT_POLL_INTERVAL_MS
    } else {
        poll_interval_ms
    }
}

pub fn normalize_site_url(site_url: &str) -> String {
    site_url.trim().trim_end_matches('/').to_string()
}

pub fn credential_key(site_url: &str, email: &str, api_token: &str) -> String {
    format!(
        "{}|{}|{}",
        normalize_site_url(site_url),
        email.trim(),
        api_token.trim()
    )
}

pub fn jira_connection_subtitle(connection: Option<&JiraConnection>) -> String {
    let Some(connection) = connection else {
        return "Not connected".to_string();
    };
    let site_url = connection.site_url.trim();
    let email = connection.email.trim();
    if !email.is_empty() && !site_url.is_empty() {
        format!("Connected as {email} to {site_url}")
    } else if !site_url.is_empty() {
        format!("Connected to {site_url}")
    } else {
        "Connected".to_string()
    }
}

pub fn jira_status_jql() -> String {
    JIRA_TICKET_STATUSES
        .iter()
        .map(|status| format!("\"{status}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_poll_interval_uses_the_default() {
        assert_eq!(normalize_poll_interval(1), DEFAULT_POLL_INTERVAL_MS);
        assert_eq!(normalize_poll_interval(30_000), 30_000);
    }

    #[test]
    fn credential_key_trims_and_strips_trailing_slashes() {
        assert_eq!(
            credential_key(" https://acme.atlassian.net/// ", " a@b.co ", " token "),
            "https://acme.atlassian.net|a@b.co|token"
        );
    }
}

#[cfg(test)]
pub fn sample_pull_request() -> PullRequestSummary {
    PullRequestSummary {
        id: "pull-request".to_string(),
        database_id: Some(1),
        repository_name: "githubg".to_string(),
        repository_name_with_owner: "gporrata/githubg".to_string(),
        number: 1,
        title: "Update the list".to_string(),
        url: "https://github.com/gporrata/githubg/pull/1".to_string(),
        state: PullRequestState::Open,
        created_at: "2026-12-02T15:04:05Z".to_string(),
        updated_at: "2026-12-02T15:04:05Z".to_string(),
        merged_at: None,
        author_login: Some("gporrata".to_string()),
        branch_name: "feature/abc-12-fix".to_string(),
        head_sha: Some("abc123".to_string()),
        ticket_number: Some("abc-12".to_string()),
        comment_count: 0,
        review_decision: None,
        approved: false,
        has_conflicts: false,
        is_behind: false,
        can_update_branch: false,
        can_be_merged: false,
        merge_in_progress: false,
        has_active_actions: false,
        checks_state: None,
        is_draft: false,
        action_runs: Vec::new(),
        requested_change_reviewers: Vec::new(),
        has_pending_review_request: false,
        review_thread_count: 0,
        comment_threads: Vec::new(),
    }
}
