use dioxus::prelude::*;

use crate::github;
use crate::model::ApprovedBlockReason;
use crate::model::{MergeMethod, PullRequestState, PullRequestSummary, RerunMode};
use crate::platform::{copy_text_to_clipboard, format_created_date, open_external_url};
use crate::pull_request_rules::{
    approved_block_reason, card_tone, merge_label, resolve_thread_disclosure, review_label,
    CardTone,
};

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
    let mut copied_link = use_signal(|| false);
    let mut copy_generation = use_signal(|| 0u32);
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
    let disclosure = if expanded() {
        "Collapse PR details"
    } else {
        "Expand PR details"
    };
    let created = format_created_date(&pull_request.created_at);
    let review = review_label(&pull_request);
    let merge = merge_label(&pull_request, locally_merged);
    let block_reason = approved_block_reason(&pull_request);
    let show_merge = pull_request.can_be_merged || locally_merged || merging();
    let merge_disabled = !(pull_request.can_be_merged && !merging() && !locally_merged);
    let show_rerun = block_reason == Some(ApprovedBlockReason::FailedChecks)
        && !pull_request.action_runs.is_empty();
    let show_update = pull_request.can_update_branch || updating();
    let thread_count = pull_request.comment_threads.len();
    let has_action_buttons = !pull_request.requested_change_reviewers.is_empty()
        || show_merge
        || show_rerun
        || show_update;
    let thread_panel = resolve_thread_disclosure(
        thread_count,
        has_action_buttons,
        show_rerun,
        show_merge,
        show_update,
        expanded(),
    );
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
    let open_url = pull_request.url.clone();
    let copy_url = open_url.clone();
    let copy_label = if copied_link() {
        "Copied pull request link"
    } else {
        "Copy pull request link"
    };
    rsx! {
        article { class: "{card_class}", "data-pr-id": "{pull_request.id}",
            header { class: "pr-card-header",
                if thread_panel.show_toggle {
                    button {
                        class: "thread-toggle",
                        r#type: "button",
                        aria_label: "{disclosure}",
                        aria_expanded: if expanded() { "true" } else { "false" },
                        onclick: move |_| expanded.set(!expanded()),
                        {render_thread_caret(expanded())}
                        span { class: "thread-count", "{thread_count}" }
                    }
                }
                div { class: "pr-title-block",
                    h3 { "{pull_request.title}" }
                    div { class: "pr-meta-line",
                        span { "{pull_request.repository_name_with_owner}" }
                        span { "#{pull_request.number}" }
                        span { "{pull_request.branch_name}" }
                    }
                }
                div { class: "pr-link-actions",
                    button {
                        class: "icon-button",
                        r#type: "button",
                        aria_label: "Open on GitHub",
                        onclick: move |_| open_external_url(&open_url),
                        {render_git_mark()}
                    }
                    button {
                        class: "icon-button",
                        r#type: "button",
                        aria_label: "{copy_label}",
                        onclick: move |_| {
                            let url = copy_url.clone();
                            spawn(async move {
                                if !copy_text_to_clipboard(&url).await {
                                    return;
                                }
                                let generation = copy_generation() + 1;
                                copy_generation.set(generation);
                                copied_link.set(true);
                                tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                                if copy_generation() == generation {
                                    copied_link.set(false);
                                }
                            });
                        },
                        {render_copy_mark(copied_link())}
                    }
                }
            }
            dl { class: "pr-facts",
                div { dt { "Created" } dd { "{created}" } }
                div { dt { "Comments" } dd { "{pull_request.comment_count}" } }
                div { dt { "Review" } dd { "{review}" } }
                div { dt { "Merge" } dd { "{merge}" } }
            }
            if thread_panel.show_threads || thread_panel.show_empty_message || thread_panel.show_actions {
                div { class: "thread-list",
                    if thread_panel.show_empty_message {
                        div { class: "empty-thread-list", "No review threads." }
                    }
                    if thread_panel.show_threads {
                        for thread in pull_request.comment_threads.iter().cloned() {
                            ThreadRow { key: "{thread.id}", path: thread.path.clone(), line: thread.line, body: thread.comments.first().map(|comment| comment.body_text.clone()).unwrap_or_default(), url: thread.comments.first().map(|comment| comment.url.clone()).unwrap_or_default() }
                        }
                    }
                    if thread_panel.show_actions {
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
                                show_merge_mark: true,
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
                                show_merge_mark: false,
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
                                class: "review-request-button update-branch-button",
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
                                {render_update_mark(updating())}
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
}

fn render_git_mark() -> Element {
    rsx! {
        svg {
            class: "mark",
            view_box: "0 0 24 24",
            width: "18",
            height: "18",
            path { fill: "currentColor", d: "M12 1.2 22.8 12 12 22.8 1.2 12Z" }
            g {
                fill: "var(--mark-cut)",
                stroke: "var(--mark-cut)",
                stroke_width: "2.15",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                path { fill: "none", d: "M3.4 1 10.15 7.75 10.15 16.7" }
                path { fill: "none", d: "M10.15 7.75 16.45 12.55" }
                circle { cx: "10.15", cy: "7.75", r: "1.8", stroke: "none" }
                circle { cx: "10.15", cy: "16.7", r: "1.8", stroke: "none" }
                circle { cx: "16.45", cy: "12.55", r: "1.8", stroke: "none" }
            }
        }
    }
}

fn render_update_mark(spinning: bool) -> Element {
    let class = if spinning { "mark spin-mark" } else { "mark" };
    rsx! {
        svg {
            class: "{class}",
            view_box: "0 0 24 24",
            width: "18",
            height: "18",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M20.5 12a8.5 8.5 0 1 1-2.4-6" }
            path { d: "M20.5 3.2V8h-4.8" }
            path { d: "M12 8v4.2l2.6 1.8" }
        }
    }
}

fn render_copy_mark(copied: bool) -> Element {
    rsx! {
        svg {
            class: "mark",
            view_box: "0 0 24 24",
            width: "18",
            height: "18",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            if copied {
                path { d: "M5 12.5 10 17.5 19 7" }
            } else {
                rect { x: "9", y: "9", width: "11", height: "11", rx: "2" }
                path { d: "M5 15V5h10" }
            }
        }
    }
}

fn render_thread_caret(expanded: bool) -> Element {
    let path = if expanded {
        "m6 9 6 6 6-6"
    } else {
        "m9 18 6-6-6-6"
    };
    rsx! {
        svg {
            class: "caret",
            view_box: "0 0 24 24",
            width: "18",
            height: "18",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "{path}" }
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
            description:
                "The commits from this branch will be combined into one commit in the base branch.",
            swatch_class: "swatch-accent",
        },
        ActionChoice {
            value: "MERGE".to_string(),
            label: "Create a merge commit",
            description:
                "All commits from this branch will be added to the base branch via a merge commit.",
            swatch_class: "swatch-merge",
        },
        ActionChoice {
            value: "REBASE".to_string(),
            label: "Rebase and merge",
            description:
                "The commits from this branch will be rebased and added to the base branch.",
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
            description:
                "Runs every job in the workflow run again, including jobs that already passed.",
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
    if value == "all" {
        RerunMode::All
    } else {
        RerunMode::Failed
    }
}
