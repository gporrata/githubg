use std::collections::HashSet;

use chrono::Utc;

use crate::model::{
    credential_key, jira_connection_subtitle, IconColor, JiraConnection, JiraTicket,
    PullRequestSummary, ThemeId,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisibleTab {
    OpenPullRequests,
    Jira,
}

#[derive(Clone)]
pub struct Session {
    pub theme: ThemeId,
    pub active_tab: VisibleTab,
    pub pull_requests: Vec<PullRequestSummary>,
    pub pull_error: Option<String>,
    pub pull_loaded: bool,
    pub pull_refreshing: bool,
    pub pull_initial_loading: bool,
    pub jira_tickets: Vec<JiraTicket>,
    pub jira_error: Option<String>,
    pub jira_loaded: bool,
    pub jira_refreshing: bool,
    pub jira_initial_loading: bool,
    pub settings_open: bool,
    pub site_url: String,
    pub email: String,
    pub api_token: String,
    pub verified_key: Option<String>,
    pub jira_form_error: Option<String>,
    pub jira_verifying: bool,
    pub credentials_ready: bool,
    pub stored_connection: Option<JiraConnection>,
    pub next_refresh_at: i64,
    pub now_ms: i64,
    pub highlighted_id: Option<String>,
    pub locally_merged: HashSet<String>,
    pub pending_icon: Option<(IconColor, usize)>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            theme: ThemeId::System,
            active_tab: VisibleTab::OpenPullRequests,
            pull_requests: Vec::new(),
            pull_error: None,
            pull_loaded: false,
            pull_refreshing: false,
            pull_initial_loading: true,
            jira_tickets: Vec::new(),
            jira_error: None,
            jira_loaded: false,
            jira_refreshing: false,
            jira_initial_loading: false,
            settings_open: false,
            site_url: String::new(),
            email: String::new(),
            api_token: String::new(),
            verified_key: None,
            jira_form_error: None,
            jira_verifying: false,
            credentials_ready: false,
            stored_connection: None,
            next_refresh_at: 0,
            now_ms: now_millis(),
            highlighted_id: None,
            locally_merged: HashSet::new(),
            pending_icon: None,
        }
    }
}

impl Session {
    pub fn refresh_seconds(&self) -> i64 {
        let remaining = self.next_refresh_at.saturating_sub(self.now_ms);
        if remaining <= 0 {
            0
        } else {
            (remaining + 999) / 1000
        }
    }

    pub fn form_key(&self) -> String {
        credential_key(&self.site_url, &self.email, &self.api_token)
    }

    pub fn credentials_complete(&self) -> bool {
        !self.site_url.trim().is_empty()
            && !self.email.trim().is_empty()
            && !self.api_token.trim().is_empty()
    }

    pub fn jira_verified(&self) -> bool {
        self.verified_key.as_deref() == Some(self.form_key().as_str())
    }

    pub fn connection_subtitle(&self) -> String {
        jira_connection_subtitle(self.stored_connection.as_ref())
    }
}

pub fn now_millis() -> i64 {
    Utc::now().timestamp_millis()
}
