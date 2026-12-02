use dioxus::prelude::*;

use crate::github;
use crate::model::{MergeMethod, PullRequestState, PullRequestSummary, RerunMode};
use crate::platform::format_created_date;
use crate::pull_request_rules::{approved_block_reason, card_tone, merge_label, review_label, CardTone};
use crate::model::ApprovedBlockReason;

use super::actions::{
    merge_pull_request, refresh_pull_requests, request_pull_request_reviews, rerun_workflow_runs,
    update_pull_request_branch,
};
use super::multi_state::{ActionChoice, MultiStateButton};
use super::session::Session;

#[component]
pub fn PullRequestCard(session: Signal<Session>, pull_request: PullRequestSummary) -> Element {
    let mut expanded = use_signal(|| false);
    let mut merging = use_signal(|| false);
    let mut requesting = use_signal(|| false);
    let mut updating = use_signal(|| false);
    let mut rerunning = use_signal(|| false);
    let mut merge_error = use_signal(|| None::<String>);
    let mut review_error = use_signal(|| None::<String>);
    let mut update_error = use_signal(|| None::<String>);
    let mut rerun_error = use_signal(|| None::<String>);
    let mut merge_method = use_signal(|| github::store().merge_method(&pull_request.id));
    let mut rerun_mode = use_signal(|| RerunMode::Failed);
    let locally_merged = session.read().locally_merged.contains(&pull_request.id);
    let highlighted = session.read().highlighted_id.as_deref() == Some(pull_request.id.as_str());
    let running = merging()
        || updating()
        || rerunning()
        || locally_merged
        || pull_request.merge_in_progress
        || (pull_request.state == PullRequestState::Merged && pull_request.has_active_actions);
    let tone = match card_tone(&pull_request) {
        CardTone::Merged => "tone-merged",
        CardTone::Conflict => "tone-conflict",
        CardTone::Mergeable => "tone-mergeable",
        CardTone::Warning => "tone-warning",
    };
    let draft_class = if pull_request.is_draft { "draft" } else { "" };
    let highlight_class = if highlighted { "highlighted" } else { "" };
    let running_class = if running { "running" } else { "" };
    let card_class = format!("pr-card {tone} {draft_class} {highlight_class} {running_class}");
    let disclosure = if expanded() { "Collapse PR details" } else { "Expand PR details" };
    let created = format_created_date(&pull_request.created_at);
    let review = review_label(&pull_request);
    let merge = merge_label(&pull_request, locally_merged);
    let block_reason = approved_block_reason(&pull_request);
    let show_merge = pull_request.can_be_merged || locally_merged || merging();
    let merge_disabled = !(pull_request.can_be_merged && !merging() && !locally_merged);
    let show_rerun = block_reason == Some(ApprovedBlockReason::FailedChecks) && !pull_request.action_runs.is_empty();
    let show_update = block_reason == Some(ApprovedBlockReason::OutOfDate);
    let review_pull_request_id = pull_request.id.clone();
    let merge_method_id = pull_request.id.clone();
    let merge_action_id = pull_request.id.clone();
    let update_pull_request_id = pull_request.id.clone();
    let repository_name = pull_request.repository_name_with_owner.clone();
    let reviewer_ids: Vec<String> = pull_request
        .requested_change_reviewers
        .iter()
        .map(|reviewer| reviewer.id.clone())
        .collect();
    let run_ids: Vec<u64> = pull_request.action_runs.iter().map(|run| run.id).collect();
    rsx! {
        article { class: "{card_class}", "data-pr-id": "{pull_request.id}",
            header { class: "pr-card-header",
                button {
                    class: "expand-button",
                    r#type: "button",
                    aria_label: "{disclosure}",
                    aria_expanded: if expanded() { "true" } else { "false" },
                    onclick: move |_| expanded.set(!expanded()),
                    if expanded() { "▾" } else { "▸" }
                }
                div { class: "pr-title-block",
                    h3 { "{pull_request.title}" }
                    div { class: "pr-meta-line",
                        span { "{pull_request.repository_name_with_owner}" }
                        span { "#{pull_request.number}" }
                        span { "{pull_request.branch_name}" }
                    }
                }
                a { href: "{pull_request.url}", target: "_blank", rel: "noreferrer", "GitHub" }
            }
            dl { class: "pr-facts",
                div { dt { "Created" } dd { "{created}" } }
                div { dt { "Comments" } dd { "{pull_request.comment_count}" } }
                div { dt { "Review" } dd { "{review}" } }
                div { dt { "Merge" } dd { "{merge}" } }
            }
            if expanded() {
                div { class: "thread-list",
                    if pull_request.comment_threads.is_empty() {
                        div { class: "empty-thread-list", "No review threads." }
                    } else {
                        for thread in pull_request.comment_threads.iter().cloned() {
                            ThreadRow { key: "{thread.id}", path: thread.path.clone(), line: thread.line, body: thread.comments.first().map(|comment| comment.body_text.clone()).unwrap_or_default(), url: thread.comments.first().map(|comment| comment.url.clone()).unwrap_or_default() }
                        }
                    }
                    div { class: "merge-row",
                        if !pull_request.requested_change_reviewers.is_empty() {
                            button {
                                class: "review-request-button",
                                r#type: "button",
                                disabled: requesting(),
                                onclick: move |_| {
                                    if requesting() { return; }
                                    requesting.set(true);
                                    review_error.set(None);
                                    let pull_request_id = review_pull_request_id.clone();
                                    let reviewer_ids = reviewer_ids.clone();
                                    let session = session;
                                    spawn(async move {
                                        match request_pull_request_reviews(pull_request_id, reviewer_ids).await {
                                            Ok(()) => refresh_pull_requests(session).await,
                                            Err(message) => review_error.set(Some(message)),
                                        }
                                        requesting.set(false);
                                    });
                                },
                                if requesting() { "Requesting" } else { "Request re-review" }
                            }
                        }
                        if show_merge {
                            MultiStateButton {
                                accessible_name: "Merge pull request".to_string(),
                                disabled: merge_disabled,
                                busy: merging(),
                                busy_label: "Merging",
                                choices: merge_choices(),
                                selected: merge_method().value().to_string(),
                                on_select: move |value: String| {
                                    if let Some(method) = parse_merge_method(&value) {
                                        merge_method.set(method);
                                        github::store().set_merge_method(&merge_method_id, method);
                                    }
                                },
                                on_action: move |_| {
                                    if merge_disabled || merging() { return; }
                                    merging.set(true);
                                    merge_error.set(None);
                                    let pull_request_id = merge_action_id.clone();
                                    let method = merge_method();
                                    let mut session = session;
                                    spawn(async move {
                                        match merge_pull_request(pull_request_id.clone(), method).await {
                                            Ok(()) => {
                                                session.write().locally_merged.insert(pull_request_id);
                                                refresh_pull_requests(session).await;
                                            }
                                            Err(message) => merge_error.set(Some(message)),
                                        }
                                        merging.set(false);
                                    });
                                },
                            }
                        }
                        if show_rerun {
                            MultiStateButton {
                                accessible_name: "Rerun workflow jobs".to_string(),
                                disabled: rerunning(),
                                busy: rerunning(),
                                busy_label: "Rerunning",
                                choices: rerun_choices(),
                                selected: rerun_mode().value().to_string(),
                                on_select: move |value: String| rerun_mode.set(parse_rerun_mode(&value)),
                                on_action: move |_| {
                                    if rerunning() { return; }
                                    rerunning.set(true);
                                    rerun_error.set(None);
                                    let repository_name = repository_name.clone();
                                    let run_ids = run_ids.clone();
                                    let mode = rerun_mode();
                                    let session = session;
                                    spawn(async move {
                                        match rerun_workflow_runs(repository_name, run_ids, mode).await {
                                            Ok(()) => refresh_pull_requests(session).await,
                                            Err(message) => rerun_error.set(Some(message)),
                                        }
                                        rerunning.set(false);
                                    });
                                },
                            }
                        }
                        if show_update {
                            button {
                                class: "review-request-button",
                                r#type: "button",
                                disabled: updating(),
                                onclick: move |_| {
                                    if updating() { return; }
                                    updating.set(true);
                                    update_error.set(None);
                                    let pull_request_id = update_pull_request_id.clone();
                                    let session = session;
                                    spawn(async move {
                                        match update_pull_request_branch(pull_request_id).await {
                                            Ok(()) => refresh_pull_requests(session).await,
                                            Err(message) => update_error.set(Some(message)),
                                        }
                                        updating.set(false);
                                    });
                                },
                                if updating() { span { class: "spin" } }
                                if updating() { "Updating" } else { "Update Branch" }
                            }
                        }
                        if let Some(message) = merge_error() { p { class: "action-error", "{message}" } }
                        if let Some(message) = review_error() { p { class: "action-error", "{message}" } }
                        if let Some(message) = update_error() { p { class: "action-error", "{message}" } }
                        if let Some(message) = rerun_error() { p { class: "action-error", "{message}" } }
                    }
                }
            }
        }
    }
}

#[component]
fn ThreadRow(path: String, line: Option<i64>, body: String, url: String) -> Element {
    let heading = match line {
        Some(line) => format!("{path}:{line}"),
        None => path.clone(),
    };
    let has_text = !body.trim().is_empty();
    rsx! {
        section { class: "thread-row",
            div { class: "thread-heading",
                span { "{heading}" }
                if has_text && !url.is_empty() {
                    a { href: "{url}", target: "_blank", rel: "noreferrer", "Thread" }
                }
            }
            p { if has_text { "{body}" } else { "No comment text available." } }
        }
    }
}

fn merge_choices() -> Vec<ActionChoice> {
    vec![
        ActionChoice {
            value: "SQUASH".to_string(),
            label: "Squash and merge",
            description: "The commits from this branch will be combined into one commit in the base branch.",
            swatch_class: "swatch-accent",
        },
        ActionChoice {
            value: "MERGE".to_string(),
            label: "Create a merge commit",
            description: "All commits from this branch will be added to the base branch via a merge commit.",
            swatch_class: "swatch-merge",
        },
        ActionChoice {
            value: "REBASE".to_string(),
            label: "Rebase and merge",
            description: "The commits from this branch will be rebased and added to the base branch.",
            swatch_class: "swatch-rebase",
        },
    ]
}

fn rerun_choices() -> Vec<ActionChoice> {
    vec![
        ActionChoice {
            value: "failed".to_string(),
            label: "Rerun failed jobs",
            description: "Runs only the jobs that failed or were canceled in the workflow run.",
            swatch_class: "swatch-danger",
        },
        ActionChoice {
            value: "all".to_string(),
            label: "Rerun all jobs",
            description: "Runs every job in the workflow run again, including jobs that already passed.",
            swatch_class: "swatch-merge",
        },
    ]
}

fn parse_merge_method(value: &str) -> Option<MergeMethod> {
    match value {
        "SQUASH" => Some(MergeMethod::Squash),
        "MERGE" => Some(MergeMethod::Merge),
        "REBASE" => Some(MergeMethod::Rebase),
        _ => None,
    }
}

fn parse_rerun_mode(value: &str) -> RerunMode {
    if value == "all" { RerunMode::All } else { RerunMode::Failed }
}
