use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use dioxus::prelude::*;

use crate::github::{self, record_merge_outcome};
use crate::jira::{self, verify_jira_credentials};
use crate::model::{MergeMethod, PullRequestState, RerunMode};
use crate::pull_request_rules::{open_pull_request_count, status_icon_color};

use super::session::{now_millis, Session, VisibleTab};

static PULL_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static JIRA_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static CREDENTIAL_GENERATION: AtomicU64 = AtomicU64::new(0);
static HIGHLIGHT_GENERATION: AtomicU64 = AtomicU64::new(0);
static LOOPS_STARTED: AtomicBool = AtomicBool::new(false);

struct FlightGuard(&'static AtomicBool);

impl Drop for FlightGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub fn start_loops(mut session: Signal<Session>) {
    if LOOPS_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let verified = {
        let stored = github::store();
        let mut view = session.write();
        view.theme = stored.theme();
        view.now_ms = now_millis();
        if let Some(connection) = stored.jira_connection() {
            view.site_url = connection.site_url.clone();
            view.email = connection.email.clone();
            view.api_token = connection.api_token.clone();
            view.verified_key = Some(jira::jira_form_key(
                &connection.site_url,
                &connection.email,
                &connection.api_token,
            ));
            view.stored_connection = Some(connection);
        }
        view.credentials_ready = true;
        view.next_refresh_at = view.now_ms + stored.poll_interval_ms() as i64;
        view.verified_key.is_some()
    };
    spawn(async move {
        refresh_pull_requests(session).await;
        loop {
            let interval = github::store().poll_interval_ms();
            loop {
                let now = now_millis();
                let next = session.read().next_refresh_at;
                if github::store().poll_interval_ms() != interval || now >= next {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            let interval_now = github::store().poll_interval_ms();
            session.write().next_refresh_at = now_millis() + interval_now as i64;
            if interval_now != interval {
                continue;
            }
            refresh_pull_requests(session).await;
        }
    });
    spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            session.write().now_ms = now_millis();
        }
    });
    if verified {
        spawn(async move {
            refresh_jira_tickets(session).await;
        });
    }
}

pub async fn refresh_pull_requests(mut session: Signal<Session>) {
    if PULL_IN_FLIGHT
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let _guard = FlightGuard(&PULL_IN_FLIGHT);
    {
        let mut view = session.write();
        view.pull_refreshing = true;
        view.pull_error = None;
        if !view.pull_loaded {
            view.pull_initial_loading = true;
        }
    }
    match github::load_viewer_pull_requests().await {
        Ok(pull_requests) => {
            let color = status_icon_color(&pull_requests);
            let open_count = open_pull_request_count(&pull_requests);
            let mut view = session.write();
            view.locally_merged.retain(|pull_request_id| {
                match pull_requests
                    .iter()
                    .find(|pull_request| &pull_request.id == pull_request_id)
                {
                    None => false,
                    Some(pull_request) => {
                        !(pull_request.state == PullRequestState::Merged
                            && !pull_request.has_active_actions)
                    }
                }
            });
            view.pull_requests = pull_requests;
            view.pull_loaded = true;
            view.pull_error = None;
            view.pull_initial_loading = false;
            view.pull_refreshing = false;
            view.pending_icon = Some((color, open_count));
        }
        Err(message) => {
            let mut view = session.write();
            view.pull_error = Some(fallback_message(message, "Unable to load pull requests."));
            view.pull_initial_loading = false;
            view.pull_refreshing = false;
        }
    }
}

pub async fn refresh_jira_tickets(mut session: Signal<Session>) {
    if JIRA_IN_FLIGHT
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let _guard = FlightGuard(&JIRA_IN_FLIGHT);
    let connection = github::store().jira_connection();
    {
        let mut view = session.write();
        view.jira_refreshing = true;
        view.jira_error = None;
        if !view.jira_loaded {
            view.jira_initial_loading = true;
        }
    }
    let result = match connection {
        Some(connection) => jira::load_jira_tickets(&connection).await,
        None => Err("Enter a Jira URL, email, and API token first.".to_string()),
    };
    match result {
        Ok(tickets) => {
            let mut view = session.write();
            view.jira_tickets = tickets;
            view.jira_loaded = true;
            view.jira_error = None;
            view.jira_initial_loading = false;
            view.jira_refreshing = false;
        }
        Err(message) => {
            let mut view = session.write();
            view.jira_error = Some(fallback_message(message, "Unable to load Jira tickets."));
            view.jira_initial_loading = false;
            view.jira_refreshing = false;
        }
    }
}

pub fn schedule_jira_verification(mut session: Signal<Session>) {
    let generation = CREDENTIAL_GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    spawn(async move {
        tokio::time::sleep(Duration::from_millis(700)).await;
        if CREDENTIAL_GENERATION.load(Ordering::Relaxed) != generation
            || !session.read().credentials_ready
        {
            return;
        }
        let (site_url, email, api_token, verified_key) = {
            let view = session.read();
            (
                view.site_url.clone(),
                view.email.clone(),
                view.api_token.clone(),
                view.verified_key.clone(),
            )
        };
        if site_url.trim().is_empty() || email.trim().is_empty() || api_token.trim().is_empty() {
            let mut view = session.write();
            view.jira_form_error = None;
            view.verified_key = None;
            view.jira_tickets.clear();
            view.jira_loaded = false;
            view.jira_error = None;
            view.jira_initial_loading = false;
            return;
        }
        let form_key = jira::jira_form_key(&site_url, &email, &api_token);
        if verified_key.as_deref() == Some(form_key.as_str()) {
            return;
        }
        {
            let mut view = session.write();
            view.jira_verifying = true;
            view.jira_form_error = None;
        }
        match verify_jira_credentials(&site_url, &email, &api_token).await {
            Ok(connection) => {
                if CREDENTIAL_GENERATION.load(Ordering::Relaxed) != generation {
                    return;
                }
                github::store().set_jira_connection(connection.clone());
                {
                    let mut view = session.write();
                    view.stored_connection = Some(connection);
                    view.verified_key = Some(form_key);
                    view.jira_form_error = None;
                    view.jira_verifying = false;
                    view.jira_loaded = false;
                    view.jira_tickets.clear();
                }
                refresh_jira_tickets(session).await;
            }
            Err(message) => {
                if CREDENTIAL_GENERATION.load(Ordering::Relaxed) != generation {
                    return;
                }
                let mut view = session.write();
                view.jira_form_error =
                    Some(fallback_message(message, "Unable to verify Jira access."));
                view.verified_key = None;
                view.jira_tickets.clear();
                view.jira_loaded = false;
                view.jira_verifying = false;
            }
        }
    });
}

pub fn disconnect_jira(mut session: Signal<Session>) {
    let _ = CREDENTIAL_GENERATION.fetch_add(1, Ordering::Relaxed);
    github::store().clear_jira_connection();
    let mut view = session.write();
    view.site_url.clear();
    view.email.clear();
    view.api_token.clear();
    view.verified_key = None;
    view.jira_form_error = None;
    view.jira_tickets.clear();
    view.jira_loaded = false;
    view.jira_error = None;
    view.jira_verifying = false;
    view.jira_initial_loading = false;
    view.stored_connection = None;
}

pub fn highlight_pull_request(mut session: Signal<Session>, pull_request_id: String) {
    session.write().active_tab = VisibleTab::OpenPullRequests;
    let present = session
        .read()
        .pull_requests
        .iter()
        .any(|pull_request| pull_request.id == pull_request_id);
    if !present {
        return;
    }
    let generation = HIGHLIGHT_GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    session.write().highlighted_id = Some(pull_request_id.clone());
    let selector_id = pull_request_id.replace('\\', "\\\\").replace('"', "\\\"");
    spawn(async move {
        tokio::time::sleep(Duration::from_millis(50)).await;
        document::eval(&format!(
            "document.querySelector('[data-pr-id=\"{selector_id}\"]')?.scrollIntoView({{block:'center',behavior:'smooth'}})"
        ));
        tokio::time::sleep(Duration::from_millis(2400)).await;
        if HIGHLIGHT_GENERATION.load(Ordering::Relaxed) == generation {
            let mut view = session.write();
            if view.highlighted_id.as_deref() == Some(pull_request_id.as_str()) {
                view.highlighted_id = None;
            }
        }
    });
}

pub fn set_theme(mut session: Signal<Session>, theme: crate::model::ThemeId) {
    github::store().set_theme(theme);
    session.write().theme = theme;
}

pub async fn merge_pull_request(
    pull_request_id: String,
    merge_method: MergeMethod,
) -> Result<(), String> {
    let outcome = github::merge_pull_request(&pull_request_id, merge_method)
        .await
        .map_err(|message| fallback_message(message, "Merge failed."))?;
    record_merge_outcome(&pull_request_id, &outcome);
    Ok(())
}

pub async fn request_pull_request_reviews(
    pull_request_id: String,
    user_ids: Vec<String>,
) -> Result<(), String> {
    github::request_pull_request_reviews(&pull_request_id, &user_ids)
        .await
        .map_err(|message| fallback_message(message, "Review request failed."))
}

pub async fn update_pull_request_branch(pull_request_id: String) -> Result<(), String> {
    github::update_pull_request_branch(&pull_request_id)
        .await
        .map_err(|message| fallback_message(message, "Update branch failed."))
}

pub async fn rerun_workflow_runs(
    repository_name_with_owner: String,
    run_ids: Vec<u64>,
    rerun_mode: RerunMode,
) -> Result<(), String> {
    github::rerun_workflow_runs(
        &repository_name_with_owner,
        &run_ids,
        rerun_mode == RerunMode::Failed,
    )
    .await
    .map_err(|message| fallback_message(message, "Rerun failed."))
}

fn fallback_message(message: String, fallback: &str) -> String {
    if message.trim().is_empty() {
        fallback.to_string()
    } else {
        message
    }
}
