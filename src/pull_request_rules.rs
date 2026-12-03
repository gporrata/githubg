use std::cmp::Ordering;
use std::collections::BTreeMap;

use chrono::{DateTime, Local, TimeDelta, Utc};

use crate::model::{
    ActionRun, ApprovedBlockReason, IconColor, PullRequestState, PullRequestSummary,
    ReviewDecision, Reviewer,
};

const FAILED_CHECK_CONCLUSIONS: [&str; 5] = [
    "ACTION_REQUIRED",
    "CANCELLED",
    "FAILURE",
    "STARTUP_FAILURE",
    "TIMED_OUT",
];
const FAILED_STATUS_STATES: [&str; 2] = ["ERROR", "FAILURE"];
const MERGEABLE_STATES: [&str; 3] = ["CLEAN", "HAS_HOOKS", "UNSTABLE"];

pub fn parse_ticket_key(branch_name: &str) -> Option<String> {
    let characters: Vec<char> = branch_name.chars().collect();
    let mut index = 0;
    while index < characters.len() {
        if characters[index].is_ascii_alphabetic() {
            let start = index;
            while index < characters.len() && characters[index].is_ascii_alphabetic() {
                index += 1;
            }
            if index < characters.len() && characters[index] == '-' {
                let digits = index + 1;
                index = digits;
                while index < characters.len() && characters[index].is_ascii_digit() {
                    index += 1;
                }
                if index > digits {
                    return Some(branch_name[start..index].to_ascii_lowercase());
                }
            }
        } else {
            index += 1;
        }
    }
    None
}

pub fn compare_text_numerically(left: &str, right: &str) -> Ordering {
    let left_chars: Vec<char> = left.chars().collect();
    let right_chars: Vec<char> = right.chars().collect();
    let mut left_index = 0;
    let mut right_index = 0;
    while left_index < left_chars.len() && right_index < right_chars.len() {
        let left_is_digit = left_chars[left_index].is_ascii_digit();
        let right_is_digit = right_chars[right_index].is_ascii_digit();
        if left_is_digit && right_is_digit {
            let left_end = digit_end(&left_chars, left_index);
            let right_end = digit_end(&right_chars, right_index);
            let number_order = compare_digit_runs(
                &left_chars[left_index..left_end].iter().collect::<String>(),
                &right_chars[right_index..right_end]
                    .iter()
                    .collect::<String>(),
            );
            if number_order != Ordering::Equal {
                return number_order;
            }
            left_index = left_end;
            right_index = right_end;
            continue;
        }
        let left_char = left_chars[left_index].to_ascii_lowercase();
        let right_char = right_chars[right_index].to_ascii_lowercase();
        let char_order = left_char.cmp(&right_char);
        if char_order != Ordering::Equal {
            return char_order;
        }
        left_index += 1;
        right_index += 1;
    }
    left_chars.len().cmp(&right_chars.len())
}

fn digit_end(characters: &[char], start: usize) -> usize {
    let mut index = start;
    while index < characters.len() && characters[index].is_ascii_digit() {
        index += 1;
    }
    index
}

fn compare_digit_runs(left: &str, right: &str) -> Ordering {
    let left_number = strip_leading_zeros(left);
    let right_number = strip_leading_zeros(right);
    left_number
        .len()
        .cmp(&right_number.len())
        .then_with(|| left_number.cmp(right_number))
}

fn strip_leading_zeros(value: &str) -> &str {
    let stripped = value.trim_start_matches('0');
    if stripped.is_empty() {
        "0"
    } else {
        stripped
    }
}

pub fn compare_pull_requests(left: &PullRequestSummary, right: &PullRequestSummary) -> Ordering {
    match (left.ticket_number.is_none(), right.ticket_number.is_none()) {
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    let branch_order = compare_text_numerically(&left.branch_name, &right.branch_name);
    if branch_order != Ordering::Equal {
        return branch_order;
    }
    let ticket_order = compare_optional_text(
        left.ticket_number.as_deref(),
        right.ticket_number.as_deref(),
    );
    if ticket_order != Ordering::Equal {
        return ticket_order;
    }
    left.repository_name_with_owner
        .cmp(&right.repository_name_with_owner)
}

fn compare_optional_text(left: Option<&str>, right: Option<&str>) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(left), Some(right)) => compare_text_numerically(left, right),
    }
}

pub fn sort_pull_requests(pull_requests: &mut [PullRequestSummary]) {
    pull_requests.sort_by(compare_pull_requests);
}

pub fn deduplicate_pull_requests(
    pull_requests: Vec<PullRequestSummary>,
) -> Vec<PullRequestSummary> {
    let mut pull_requests_by_id = BTreeMap::new();
    for pull_request in pull_requests {
        pull_requests_by_id.insert(pull_request.id.clone(), pull_request);
    }
    let mut pull_requests: Vec<_> = pull_requests_by_id.into_values().collect();
    sort_pull_requests(&mut pull_requests);
    pull_requests
}

pub fn has_open_conflicts(pull_request: &PullRequestSummary) -> bool {
    pull_request.state == PullRequestState::Open && pull_request.has_conflicts
}

pub fn can_merge_from_github(state: PullRequestState, mergeable: &str, merge_state: &str) -> bool {
    state == PullRequestState::Open
        && mergeable == "MERGEABLE"
        && MERGEABLE_STATES.contains(&merge_state)
}

pub fn can_update_branch_from_github(
    state: PullRequestState,
    merge_state: &str,
    viewer_can_update_branch: bool,
) -> bool {
    state == PullRequestState::Open && merge_state == "BEHIND" && viewer_can_update_branch
}

pub fn github_has_conflicts(mergeable: &str, merge_state: &str) -> bool {
    mergeable == "CONFLICTING" || merge_state == "DIRTY"
}

pub fn approved_block_reason(pull_request: &PullRequestSummary) -> Option<ApprovedBlockReason> {
    if pull_request.state != PullRequestState::Open || !pull_request.approved {
        return None;
    }
    if pull_request.has_conflicts {
        return Some(ApprovedBlockReason::Conflicts);
    }
    if pull_request.checks_state.as_deref() == Some("ERROR")
        || pull_request.checks_state.as_deref() == Some("FAILURE")
    {
        return Some(ApprovedBlockReason::FailedChecks);
    }
    if pull_request.is_behind {
        Some(ApprovedBlockReason::OutOfDate)
    } else if pull_request.checks_state.as_deref() == Some("EXPECTED")
        || pull_request.checks_state.as_deref() == Some("PENDING")
    {
        Some(ApprovedBlockReason::ActionsPending)
    } else {
        None
    }
}

pub fn has_unaddressed_requested_changes(pull_request: &PullRequestSummary) -> bool {
    if pull_request.review_decision != Some(ReviewDecision::ChangesRequested) {
        return false;
    }
    let active_thread_count = pull_request
        .comment_threads
        .iter()
        .filter(|thread| !thread.is_resolved && !thread.is_outdated)
        .count();
    active_thread_count > 0
        || pull_request.comment_threads.is_empty()
        || (pull_request.comment_threads.len() as i64) < pull_request.review_thread_count
}

pub fn has_addressed_requested_changes(pull_request: &PullRequestSummary) -> bool {
    pull_request.review_decision == Some(ReviewDecision::ChangesRequested)
        && !has_unaddressed_requested_changes(pull_request)
        && pull_request.has_pending_review_request
}

pub fn has_commented_pending_review(pull_request: &PullRequestSummary) -> bool {
    pull_request.comment_count > 0
        && matches!(
            pull_request.review_decision,
            None | Some(ReviewDecision::ReviewRequired)
        )
}

pub fn review_label(pull_request: &PullRequestSummary) -> &'static str {
    if pull_request.approved {
        "Approved"
    } else if has_addressed_requested_changes(pull_request) {
        "Review Pending / Changes addressed"
    } else if pull_request.review_decision == Some(ReviewDecision::ChangesRequested) {
        "Changes requested"
    } else if has_commented_pending_review(pull_request) {
        "Commented"
    } else {
        "Review pending"
    }
}

pub fn merge_label(pull_request: &PullRequestSummary, locally_merged: bool) -> &'static str {
    if locally_merged {
        return "Actions running";
    }
    if pull_request.merge_in_progress {
        return "Merging";
    }
    if pull_request.state == PullRequestState::Merged && pull_request.has_active_actions {
        return "Actions running";
    }
    if pull_request.state == PullRequestState::Merged {
        return "Merged";
    }
    if has_open_conflicts(pull_request) {
        return "Conflicts";
    }
    match approved_block_reason(pull_request) {
        Some(ApprovedBlockReason::FailedChecks) => "Failed Checks",
        Some(ApprovedBlockReason::OutOfDate) => "Out of Date",
        Some(ApprovedBlockReason::ActionsPending) => "Actions Pending",
        Some(ApprovedBlockReason::Conflicts) => "Conflicts",
        None if !pull_request.can_be_merged => "Blocked",
        None => "Ready",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardTone {
    Merged,
    Conflict,
    Mergeable,
    Warning,
}

pub fn card_tone(pull_request: &PullRequestSummary) -> CardTone {
    if pull_request.state == PullRequestState::Merged {
        return CardTone::Merged;
    }
    if has_open_conflicts(pull_request) {
        return CardTone::Conflict;
    }
    if matches!(
        approved_block_reason(pull_request),
        Some(ApprovedBlockReason::FailedChecks | ApprovedBlockReason::OutOfDate)
    ) {
        return CardTone::Conflict;
    }
    if has_unaddressed_requested_changes(pull_request) || has_commented_pending_review(pull_request)
    {
        return CardTone::Conflict;
    }
    if pull_request.can_be_merged {
        return CardTone::Mergeable;
    }
    CardTone::Warning
}

pub fn status_icon_color(pull_requests: &[PullRequestSummary]) -> IconColor {
    if pull_requests.iter().any(|pull_request| {
        has_open_conflicts(pull_request)
            || matches!(
                approved_block_reason(pull_request),
                Some(ApprovedBlockReason::FailedChecks | ApprovedBlockReason::OutOfDate)
            )
            || has_unaddressed_requested_changes(pull_request)
            || has_commented_pending_review(pull_request)
    }) {
        return IconColor::Red;
    }
    if pull_requests
        .iter()
        .any(|pull_request| pull_request.can_be_merged)
    {
        return IconColor::Green;
    }
    if pull_requests.iter().any(|pull_request| {
        pull_request.state == PullRequestState::Merged
            || pull_request.has_active_actions
            || pull_request.merge_in_progress
    }) {
        return IconColor::LightBlue;
    }
    if pull_requests.iter().any(|pull_request| {
        !pull_request.is_draft
            && (has_addressed_requested_changes(pull_request)
                || matches!(
                    pull_request.review_decision,
                    None | Some(ReviewDecision::ReviewRequired)
                ))
    }) {
        return IconColor::Yellow;
    }
    if pull_requests
        .iter()
        .any(|pull_request| pull_request.is_draft)
    {
        return IconColor::Grey;
    }
    IconColor::White
}

pub fn open_pull_request_count(pull_requests: &[PullRequestSummary]) -> usize {
    pull_requests
        .iter()
        .filter(|pull_request| pull_request.state == PullRequestState::Open)
        .count()
}

pub fn requested_change_reviewers(reviews: &[SubmittedReview]) -> Vec<Reviewer> {
    let mut latest_by_login = BTreeMap::<String, SubmittedReview>::new();
    for review in reviews {
        if review.author_id.is_none() || review.submitted_at.is_none() {
            continue;
        }
        if review.state != "APPROVED" && review.state != "CHANGES_REQUESTED" {
            continue;
        }
        let Some(login) = review.author_login.clone() else {
            continue;
        };
        let replace = latest_by_login
            .get(&login)
            .and_then(|existing| existing.submitted_at.as_ref())
            .map(|submitted_at| {
                review.submitted_at.as_deref().unwrap_or("") > submitted_at.as_str()
            })
            .unwrap_or(true);
        if replace {
            latest_by_login.insert(login, review.clone());
        }
    }
    let mut reviewers: Vec<Reviewer> = latest_by_login
        .into_iter()
        .filter(|(_, review)| review.state == "CHANGES_REQUESTED")
        .filter_map(|(login, review)| review.author_id.map(|id| Reviewer { id, login }))
        .collect();
    reviewers.sort_by(|left, right| left.login.cmp(&right.login));
    reviewers
}

#[derive(Clone, Debug)]
pub struct SubmittedReview {
    pub state: String,
    pub submitted_at: Option<String>,
    pub author_login: Option<String>,
    pub author_id: Option<String>,
}

pub fn failed_action_runs(checks: &[CheckContext]) -> Vec<ActionRun> {
    let mut runs_by_id = BTreeMap::<u64, ActionRun>::new();
    for check in checks {
        let failed = match check.kind.as_str() {
            "CheckRun" => check
                .conclusion
                .as_deref()
                .is_some_and(|conclusion| FAILED_CHECK_CONCLUSIONS.contains(&conclusion)),
            "StatusContext" => check
                .state
                .as_deref()
                .is_some_and(|state| FAILED_STATUS_STATES.contains(&state)),
            _ => false,
        };
        if !failed {
            continue;
        }
        let Some(url) = check.details_url.as_deref() else {
            continue;
        };
        let Some(run_id) = parse_action_run_id(url) else {
            continue;
        };
        let name = check
            .name
            .clone()
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "GitHub Actions".to_string());
        runs_by_id.insert(run_id, ActionRun { id: run_id, name });
    }
    let mut runs: Vec<_> = runs_by_id.into_values().collect();
    runs.sort_by(|left, right| left.name.cmp(&right.name));
    runs
}

#[derive(Clone, Debug)]
pub struct CheckContext {
    pub kind: String,
    pub name: Option<String>,
    pub conclusion: Option<String>,
    pub state: Option<String>,
    pub details_url: Option<String>,
}

pub fn parse_action_run_id(url: &str) -> Option<u64> {
    let marker = "/actions/runs/";
    let start = url.find(marker)? + marker.len();
    let rest = &url[start..];
    let end = rest
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(rest.len());
    if end == 0 {
        return None;
    }
    rest[..end].parse().ok()
}

pub fn utc_date_of_local_midnight(now: DateTime<Local>) -> String {
    let midnight = now
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .unwrap_or(now.naive_local());
    let local_midnight = midnight.and_local_timezone(Local).single().unwrap_or(now);
    local_midnight
        .with_timezone(&Utc)
        .format("%Y-%m-%d")
        .to_string()
}

pub fn merged_on_local_day(merged_at: &str, now: DateTime<Local>) -> bool {
    let Ok(merged) = DateTime::parse_from_rfc3339(merged_at) else {
        return false;
    };
    merged.with_timezone(&Local).date_naive() == now.date_naive()
}

pub fn past_merge_visibility_cap(merged_at: &str, now: DateTime<Utc>) -> bool {
    let Ok(merged) = DateTime::parse_from_rfc3339(merged_at) else {
        return false;
    };
    now.signed_duration_since(merged.with_timezone(&Utc)) > TimeDelta::hours(24)
}

pub fn workflows_are_complete(statuses: &[Option<&str>]) -> bool {
    !statuses.is_empty() && statuses.iter().all(|status| *status == Some("completed"))
}

pub fn pull_request_link_matches(pull_request: &PullRequestSummary, ticket_key: &str) -> bool {
    let key = ticket_key.to_ascii_lowercase();
    pull_request.ticket_number.as_deref() == Some(key.as_str())
        || pull_request.branch_name.to_ascii_lowercase().contains(&key)
        || pull_request.title.to_ascii_lowercase().contains(&key)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreadDisclosure {
    pub show_toggle: bool,
    pub show_threads: bool,
    pub show_empty_message: bool,
    pub show_actions: bool,
}

pub fn resolve_thread_disclosure(
    thread_count: usize,
    has_action_buttons: bool,
    can_rerun_jobs: bool,
    can_merge: bool,
    can_update_branch: bool,
    expanded: bool,
) -> ThreadDisclosure {
    let surfaces_actions = can_rerun_jobs || can_merge || can_update_branch;
    let show_toggle = match (thread_count, has_action_buttons, surfaces_actions) {
        (0, false, _) => false,
        (0, _, true) => false,
        (1, _, false) => false,
        _ => true,
    };
    if !show_toggle {
        return ThreadDisclosure {
            show_toggle: false,
            show_threads: thread_count == 1 && !surfaces_actions,
            show_empty_message: false,
            show_actions: has_action_buttons || surfaces_actions,
        };
    }
    ThreadDisclosure {
        show_toggle: true,
        show_threads: expanded && thread_count > 0,
        show_empty_message: expanded && thread_count == 0,
        show_actions: expanded && has_action_buttons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::sample_pull_request;

    #[test]
    fn ticket_key_reads_the_first_branch_match() {
        assert_eq!(
            parse_ticket_key("feature/ABC-12-fix").as_deref(),
            Some("abc-12")
        );
        assert_eq!(parse_ticket_key("no-ticket"), None);
    }

    #[test]
    fn numeric_branch_order_ignores_case() {
        assert_eq!(compare_text_numerically("abc-2", "abc-10"), Ordering::Less);
        assert_eq!(
            compare_text_numerically("Feature", "feature"),
            Ordering::Equal
        );
    }

    #[test]
    fn pull_requests_without_tickets_sort_last() {
        let mut with_ticket = sample_pull_request();
        with_ticket.branch_name = "zzz".to_string();
        with_ticket.ticket_number = Some("abc-1".to_string());
        let mut without_ticket = sample_pull_request();
        without_ticket.id = "other".to_string();
        without_ticket.branch_name = "aaa".to_string();
        without_ticket.ticket_number = None;
        let mut pull_requests = vec![without_ticket, with_ticket];
        sort_pull_requests(&mut pull_requests);
        assert_eq!(pull_requests[0].ticket_number.as_deref(), Some("abc-1"));
    }

    #[test]
    fn later_duplicate_replaces_the_earlier_pull_request() {
        let mut first = sample_pull_request();
        first.title = "First".to_string();
        let mut second = sample_pull_request();
        second.title = "Second".to_string();
        second.has_active_actions = true;
        let pull_requests = deduplicate_pull_requests(vec![first, second]);
        assert_eq!(pull_requests.len(), 1);
        assert!(pull_requests[0].has_active_actions);
        assert_eq!(pull_requests[0].title, "Second");
    }

    #[test]
    fn commented_pending_review_is_red_and_labeled_commented() {
        let mut pull_request = sample_pull_request();
        pull_request.comment_count = 2;
        pull_request.review_decision = Some(ReviewDecision::ReviewRequired);
        assert_eq!(review_label(&pull_request), "Commented");
        assert_eq!(status_icon_color(&[pull_request]), IconColor::Red);
    }

    #[test]
    fn approved_pending_checks_that_can_merge_are_green() {
        let mut pull_request = sample_pull_request();
        pull_request.approved = true;
        pull_request.review_decision = Some(ReviewDecision::Approved);
        pull_request.can_be_merged = true;
        pull_request.checks_state = Some("PENDING".to_string());
        pull_request.is_behind = true;
        pull_request.has_conflicts = false;
        assert_eq!(
            approved_block_reason(&pull_request),
            Some(ApprovedBlockReason::OutOfDate)
        );
        pull_request.is_behind = false;
        assert_eq!(
            approved_block_reason(&pull_request),
            Some(ApprovedBlockReason::ActionsPending)
        );
        assert_eq!(merge_label(&pull_request, false), "Actions Pending");
        assert_eq!(status_icon_color(&[pull_request]), IconColor::Green);
    }

    #[test]
    fn draft_only_list_uses_the_grey_icon() {
        let mut pull_request = sample_pull_request();
        pull_request.is_draft = true;
        pull_request.ticket_number = None;
        pull_request.review_decision = Some(ReviewDecision::ReviewRequired);
        assert_eq!(status_icon_color(&[pull_request]), IconColor::Grey);
    }

    #[test]
    fn action_run_id_reads_the_actions_path() {
        assert_eq!(
            parse_action_run_id("https://github.com/acme/app/actions/runs/42/job"),
            Some(42)
        );
    }

    #[test]
    fn visibility_cap_is_strictly_after_one_day() {
        let merged_at = "2026-12-01T00:00:00Z";
        let now = DateTime::parse_from_rfc3339("2026-12-02T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert!(!past_merge_visibility_cap(merged_at, now));
        let later = now + TimeDelta::seconds(1);
        assert!(past_merge_visibility_cap(merged_at, later));
    }

    #[test]
    fn card_tone_orders_merged_conflict_and_mergeable() {
        let mut pull_request = sample_pull_request();
        pull_request.state = PullRequestState::Merged;
        assert_eq!(card_tone(&pull_request), CardTone::Merged);
        pull_request.state = PullRequestState::Open;
        pull_request.has_conflicts = true;
        assert_eq!(card_tone(&pull_request), CardTone::Conflict);
        pull_request.has_conflicts = false;
        pull_request.can_be_merged = true;
        assert_eq!(card_tone(&pull_request), CardTone::Mergeable);
        pull_request.can_be_merged = false;
        assert_eq!(card_tone(&pull_request), CardTone::Warning);
    }

    #[test]
    fn workflow_completion_requires_every_run_to_be_finished() {
        assert!(!workflows_are_complete(&[]));
        assert!(!workflows_are_complete(&[
            Some("completed"),
            Some("in_progress")
        ]));
        assert!(workflows_are_complete(&[
            Some("completed"),
            Some("completed")
        ]));
    }

    #[test]
    fn thread_disclosure_hides_an_empty_card() {
        let panel = resolve_thread_disclosure(0, false, false, false, false, true);
        assert_eq!(
            panel,
            ThreadDisclosure {
                show_toggle: false,
                show_threads: false,
                show_empty_message: false,
                show_actions: false,
            }
        );
    }

    #[test]
    fn thread_disclosure_shows_rerun_without_an_empty_thread_message() {
        let panel = resolve_thread_disclosure(0, true, true, false, false, false);
        assert!(!panel.show_toggle);
        assert!(!panel.show_threads);
        assert!(!panel.show_empty_message);
        assert!(panel.show_actions);
    }

    #[test]
    fn thread_disclosure_shows_a_single_thread_without_the_toggle() {
        let panel = resolve_thread_disclosure(1, false, false, false, false, false);
        assert!(!panel.show_toggle);
        assert!(panel.show_threads);
        assert!(!panel.show_actions);
        let with_review = resolve_thread_disclosure(1, true, false, false, false, false);
        assert!(!with_review.show_toggle);
        assert!(with_review.show_threads);
        assert!(with_review.show_actions);
    }

    #[test]
    fn thread_disclosure_keeps_the_toggle_when_several_threads_or_a_rerun_is_present() {
        let collapsed = resolve_thread_disclosure(3, false, false, false, false, false);
        assert!(collapsed.show_toggle);
        assert!(!collapsed.show_threads);
        let expanded = resolve_thread_disclosure(3, true, true, false, false, true);
        assert!(expanded.show_toggle);
        assert!(expanded.show_threads);
        assert!(!expanded.show_empty_message);
        assert!(expanded.show_actions);
        let one_thread_with_rerun = resolve_thread_disclosure(1, true, true, false, false, false);
        assert!(one_thread_with_rerun.show_toggle);
        assert!(!one_thread_with_rerun.show_threads);
        let other_actions_without_threads =
            resolve_thread_disclosure(0, true, false, false, false, true);
        assert!(other_actions_without_threads.show_toggle);
        assert!(other_actions_without_threads.show_empty_message);
        assert!(other_actions_without_threads.show_actions);
    }

    #[test]
    fn thread_disclosure_shows_a_ready_merge_like_a_rerun() {
        let without_threads = resolve_thread_disclosure(0, true, false, true, false, false);
        assert!(!without_threads.show_toggle);
        assert!(!without_threads.show_threads);
        assert!(!without_threads.show_empty_message);
        assert!(without_threads.show_actions);
        let one_thread = resolve_thread_disclosure(1, true, false, true, false, false);
        assert!(one_thread.show_toggle);
        assert!(!one_thread.show_threads);
        assert!(!one_thread.show_actions);
    }

    #[test]
    fn thread_disclosure_shows_an_update_like_a_merge() {
        let without_threads = resolve_thread_disclosure(0, true, false, false, true, false);
        assert!(!without_threads.show_toggle);
        assert!(!without_threads.show_threads);
        assert!(!without_threads.show_empty_message);
        assert!(without_threads.show_actions);
        let one_thread = resolve_thread_disclosure(1, true, false, false, true, false);
        assert!(one_thread.show_toggle);
        assert!(!one_thread.show_threads);
        assert!(!one_thread.show_actions);
    }

    #[test]
    fn branch_update_requires_an_open_pull_request_that_is_behind() {
        assert!(can_update_branch_from_github(
            PullRequestState::Open,
            "BEHIND",
            true
        ));
        assert!(!can_update_branch_from_github(
            PullRequestState::Open,
            "BEHIND",
            false
        ));
        assert!(!can_update_branch_from_github(
            PullRequestState::Open,
            "CLEAN",
            true
        ));
        assert!(!can_update_branch_from_github(
            PullRequestState::Merged,
            "BEHIND",
            true
        ));
    }
}
