use std::sync::OnceLock;
use std::time::Duration;

use chrono::Utc;
use serde_json::{json, Value};

use crate::model::{
    CommentThread, MergeMethod, MergedPullRequestRecord, PullRequestState, PullRequestSummary,
    ThreadComment,
};
use crate::pull_request_rules::{
    can_merge_from_github, can_update_branch_from_github, deduplicate_pull_requests,
    failed_action_runs, github_has_conflicts, merged_on_local_day, parse_ticket_key,
    past_merge_visibility_cap, requested_change_reviewers, utc_date_of_local_midnight,
    workflows_are_complete, CheckContext, SubmittedReview,
};
use crate::store::LocalStore;

const GRAPHQL_URL: &str = "https://api.github.com/graphql";
const PULL_REQUEST_FIELDS: &str = r#"
fragment PullRequestFields on PullRequest {
  id
  databaseId
  number
  title
  url
  state
  createdAt
  updatedAt
  mergedAt
  isDraft
  headRefName
  mergeable
  mergeStateStatus
  viewerCanUpdateBranch
  reviewDecision
  repository { id name nameWithOwner owner { login } }
  author { login }
  comments { totalCount }
  reviews(last: 50) {
    nodes {
      state
      submittedAt
      author { login ... on User { id } }
    }
  }
  reviewRequests(first: 1) { totalCount }
  reviewThreads(first: 100) {
    totalCount
    nodes {
      id
      isResolved
      isOutdated
      path
      line
      comments(first: 10) {
        nodes { id url bodyText createdAt author { login } }
      }
    }
  }
  commits(last: 1) {
    nodes {
      commit {
        oid
        statusCheckRollup {
          state
          contexts(first: 50) {
            nodes {
              __typename
              ... on CheckRun { name conclusion status detailsUrl }
              ... on StatusContext { context state targetUrl }
            }
          }
        }
      }
    }
  }
}
"#;

const SEARCH_QUERY: &str = concat!(
    "query PullRequestSearch($searchQuery: String!, $cursor: String) { search(query: $searchQuery, type: ISSUE, first: 50, after: $cursor) { pageInfo { hasNextPage endCursor } nodes { __typename ... on PullRequest { ...PullRequestFields } } } } ",
);
const NODES_QUERY: &str = concat!(
    "query PullRequestNodes($ids: [ID!]!) { nodes(ids: $ids) { __typename ... on PullRequest { ...PullRequestFields } } } ",
);
const VIEWER_QUERY: &str = "query Viewer { viewer { login } }";
const MERGE_MUTATION: &str = r#"
mutation MergePullRequest($pullRequestId: ID!, $mergeMethod: PullRequestMergeMethod!) {
  mergePullRequest(input: { pullRequestId: $pullRequestId, mergeMethod: $mergeMethod }) {
    pullRequest { mergedAt mergeCommit { oid } repository { nameWithOwner } }
  }
}
"#;
const REQUEST_REVIEWS_MUTATION: &str = r#"
mutation RequestReviews($pullRequestId: ID!, $userIds: [ID!]) {
  requestReviews(input: { pullRequestId: $pullRequestId, userIds: $userIds, union: true }) {
    pullRequest { id }
  }
}
"#;
const UPDATE_BRANCH_MUTATION: &str = r#"
mutation UpdatePullRequestBranch($pullRequestId: ID!) {
  updatePullRequestBranch(input: { pullRequestId: $pullRequestId }) { pullRequest { id } }
}
"#;

pub struct MergeOutcome {
    pub merged_at: Option<String>,
    pub merge_commit_oid: Option<String>,
    pub repository_name_with_owner: Option<String>,
}

enum WorkflowActivity {
    Complete,
    Running,
    Inactive,
}

struct Services {
    http: reqwest::Client,
    token: String,
    store: LocalStore,
}

static SERVICES: OnceLock<Services> = OnceLock::new();

pub fn install(http: reqwest::Client, token: String, store: LocalStore) {
    let _ = SERVICES.set(Services { http, token, store });
}

pub fn http() -> &'static reqwest::Client {
    &services().http
}

pub fn store() -> &'static LocalStore {
    &services().store
}

fn services() -> &'static Services {
    SERVICES.get().expect("githubg services")
}

pub fn build_http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent("githubg")
        .build()
        .map_err(|_| {
            "githubg could not start because an unexpected startup error occurred.".to_string()
        })
}

pub async fn load_viewer_pull_requests() -> Result<Vec<PullRequestSummary>, String> {
    let login = viewer_login().await?;
    let open_query = format!("is:pr is:open archived:false author:{login}");
    let open_pull_requests = search_pull_requests(&open_query).await?;
    let merged_today = search_merged_today(&login).await?;
    let tracked = load_tracked_pull_requests().await?;
    let mut pull_requests = open_pull_requests;
    pull_requests.extend(merged_today);
    pull_requests.extend(tracked);
    Ok(deduplicate_pull_requests(pull_requests))
}

pub async fn merge_pull_request(
    pull_request_id: &str,
    merge_method: MergeMethod,
) -> Result<MergeOutcome, String> {
    let data = graphql(
        MERGE_MUTATION,
        json!({ "pullRequestId": pull_request_id, "mergeMethod": merge_method.value() }),
    )
    .await?;
    let pull_request = &data["mergePullRequest"]["pullRequest"];
    Ok(MergeOutcome {
        merged_at: pull_request["mergedAt"].as_str().map(str::to_string),
        merge_commit_oid: pull_request["mergeCommit"]["oid"]
            .as_str()
            .map(str::to_string),
        repository_name_with_owner: pull_request["repository"]["nameWithOwner"]
            .as_str()
            .map(str::to_string),
    })
}

pub fn record_merge_outcome(pull_request_id: &str, outcome: &MergeOutcome) {
    let (Some(merged_at), Some(merge_commit_oid), Some(repository_name_with_owner)) = (
        outcome.merged_at.clone(),
        outcome.merge_commit_oid.clone(),
        outcome.repository_name_with_owner.clone(),
    ) else {
        return;
    };
    store().record_merge(
        pull_request_id,
        MergedPullRequestRecord {
            merged_at,
            repository_name_with_owner,
            merge_commit_oid,
            workflow_completed_at: None,
        },
    );
}

pub async fn request_pull_request_reviews(
    pull_request_id: &str,
    user_ids: &[String],
) -> Result<(), String> {
    if user_ids.is_empty() {
        return Ok(());
    }
    graphql(
        REQUEST_REVIEWS_MUTATION,
        json!({ "pullRequestId": pull_request_id, "userIds": user_ids }),
    )
    .await?;
    Ok(())
}

pub async fn update_pull_request_branch(pull_request_id: &str) -> Result<(), String> {
    graphql(
        UPDATE_BRANCH_MUTATION,
        json!({ "pullRequestId": pull_request_id }),
    )
    .await?;
    Ok(())
}

pub async fn rerun_workflow_runs(
    repository_name_with_owner: &str,
    run_ids: &[u64],
    failed_only: bool,
) -> Result<(), String> {
    let Some((owner, repo)) = split_repository(repository_name_with_owner) else {
        return Ok(());
    };
    if run_ids.is_empty() {
        return Ok(());
    }
    let endpoint = if failed_only {
        "rerun-failed-jobs"
    } else {
        "rerun"
    };
    let mut seen = Vec::new();
    for run_id in run_ids {
        if seen.contains(run_id) {
            continue;
        }
        seen.push(*run_id);
        let path = format!(
            "/repos/{}/{}/actions/runs/{run_id}/{endpoint}",
            encode_path_segment(owner),
            encode_path_segment(repo)
        );
        github_rest_empty(reqwest::Method::POST, &path, "2026-03-10").await?;
    }
    Ok(())
}

async fn viewer_login() -> Result<String, String> {
    let data = graphql(VIEWER_QUERY, json!({})).await?;
    data["viewer"]["login"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "Unable to load pull requests.".to_string())
}

async fn search_merged_today(login: &str) -> Result<Vec<PullRequestSummary>, String> {
    let merged_date = utc_date_of_local_midnight(chrono::Local::now());
    let query = format!("is:pr is:merged archived:false author:{login} merged:>={merged_date}");
    let pull_requests = search_pull_requests(&query).await?;
    let now = chrono::Local::now();
    Ok(pull_requests
        .into_iter()
        .filter(|pull_request| {
            pull_request
                .merged_at
                .as_deref()
                .is_some_and(|merged_at| merged_on_local_day(merged_at, now))
        })
        .collect())
}

async fn search_pull_requests(query: &str) -> Result<Vec<PullRequestSummary>, String> {
    let search_query = format!("{SEARCH_QUERY}{PULL_REQUEST_FIELDS}");
    let mut cursor = None;
    let mut pull_requests = Vec::new();
    loop {
        let data = graphql(
            &search_query,
            json!({ "searchQuery": query, "cursor": cursor }),
        )
        .await?;
        let nodes = data["search"]["nodes"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        for node in nodes {
            if let Some(pull_request) = map_pull_request(&node, false) {
                pull_requests.push(pull_request);
            }
        }
        let has_next = data["search"]["pageInfo"]["hasNextPage"]
            .as_bool()
            .unwrap_or(false);
        cursor = data["search"]["pageInfo"]["endCursor"]
            .as_str()
            .map(str::to_string);
        if !has_next || cursor.is_none() {
            break;
        }
    }
    Ok(pull_requests)
}

async fn load_tracked_pull_requests() -> Result<Vec<PullRequestSummary>, String> {
    let now = Utc::now();
    let records = store().merged_records();
    let mut running_ids = Vec::new();
    let mut inactive_ids = Vec::new();
    for (pull_request_id, record) in records {
        if record.workflow_completed_at.is_some()
            || past_merge_visibility_cap(&record.merged_at, now)
        {
            continue;
        }
        match workflow_activity(&record.repository_name_with_owner, &record.merge_commit_oid).await
        {
            WorkflowActivity::Complete => {
                store().mark_workflow_completed(&pull_request_id, Utc::now().to_rfc3339());
            }
            WorkflowActivity::Running => running_ids.push(pull_request_id),
            WorkflowActivity::Inactive => inactive_ids.push(pull_request_id),
        }
    }
    let mut pull_requests = load_pull_requests_by_ids(&running_ids, true).await?;
    pull_requests.extend(load_pull_requests_by_ids(&inactive_ids, false).await?);
    Ok(pull_requests)
}

async fn load_pull_requests_by_ids(
    ids: &[String],
    has_active_actions: bool,
) -> Result<Vec<PullRequestSummary>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let nodes_query = format!("{NODES_QUERY}{PULL_REQUEST_FIELDS}");
    let mut pull_requests = Vec::new();
    for chunk in ids.chunks(50) {
        let data = graphql(&nodes_query, json!({ "ids": chunk })).await?;
        let nodes = data["nodes"].as_array().cloned().unwrap_or_default();
        for node in nodes {
            if let Some(pull_request) = map_pull_request(&node, has_active_actions) {
                pull_requests.push(pull_request);
            }
        }
    }
    Ok(pull_requests)
}

async fn workflow_activity(repository_name_with_owner: &str, commit_sha: &str) -> WorkflowActivity {
    let Some((owner, repo)) = split_repository(repository_name_with_owner) else {
        return WorkflowActivity::Inactive;
    };
    let path = format!(
        "/repos/{}/{}/actions/runs",
        encode_path_segment(owner),
        encode_path_segment(repo)
    );
    let Ok(response) = services()
        .http
        .get(format!("https://api.github.com{path}"))
        .bearer_auth(&services().token)
        .header("accept", "application/vnd.github+json")
        .header("x-github-api-version", "2022-11-28")
        .query(&[("head_sha", commit_sha), ("per_page", "20")])
        .send()
        .await
    else {
        return WorkflowActivity::Inactive;
    };
    if !response.status().is_success() {
        return WorkflowActivity::Inactive;
    }
    let Ok(body) = response.json::<Value>().await else {
        return WorkflowActivity::Inactive;
    };
    let Some(runs) = body["workflow_runs"].as_array() else {
        return WorkflowActivity::Inactive;
    };
    let statuses: Vec<Option<&str>> = runs.iter().map(|run| run["status"].as_str()).collect();
    if workflows_are_complete(&statuses) {
        WorkflowActivity::Complete
    } else if statuses.is_empty() {
        WorkflowActivity::Inactive
    } else {
        WorkflowActivity::Running
    }
}

async fn graphql(query: &str, variables: Value) -> Result<Value, String> {
    let response = services()
        .http
        .post(GRAPHQL_URL)
        .header("authorization", format!("token {}", services().token))
        .header("accept", "application/vnd.github+json")
        .json(&json!({ "query": query, "variables": variables }))
        .send()
        .await
        .map_err(|error| format!("GitHub request failed: {error}"))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| format!("GitHub request failed: {error}"))?;
    if !status.is_success() {
        return Err(http_failure(status, &body));
    }
    let payload: Value =
        serde_json::from_str(&body).map_err(|error| format!("GitHub request failed: {error}"))?;
    if let Some(message) = payload["errors"]
        .as_array()
        .and_then(|errors| errors.first())
        .and_then(|error| error["message"].as_str())
    {
        return Err(message.to_string());
    }
    payload
        .get("data")
        .cloned()
        .ok_or_else(|| "Unable to load pull requests.".to_string())
}

async fn github_rest_empty(
    method: reqwest::Method,
    path: &str,
    api_version: &str,
) -> Result<(), String> {
    let response = services()
        .http
        .request(method, format!("https://api.github.com{path}"))
        .bearer_auth(&services().token)
        .header("accept", "application/vnd.github+json")
        .header("x-github-api-version", api_version)
        .send()
        .await
        .map_err(|error| format!("GitHub request failed: {error}"))?;
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    let body = response.text().await.unwrap_or_default();
    Err(http_failure(status, &body))
}

fn http_failure(status: reqwest::StatusCode, body: &str) -> String {
    format!(
        "GitHub request failed: {} {} {body}",
        status.as_u16(),
        status.canonical_reason().unwrap_or("")
    )
    .trim()
    .to_string()
}

fn map_pull_request(node: &Value, has_active_actions: bool) -> Option<PullRequestSummary> {
    if let Some(kind) = node.get("__typename").and_then(Value::as_str) {
        if kind != "PullRequest" {
            return None;
        }
    }
    let id = node.get("id").and_then(Value::as_str)?.to_string();
    let branch_name = node["headRefName"].as_str().unwrap_or("").to_string();
    let state = PullRequestState::parse(node["state"].as_str().unwrap_or(""));
    let mergeable = node["mergeable"].as_str().unwrap_or("UNKNOWN");
    let merge_state = node["mergeStateStatus"].as_str().unwrap_or("UNKNOWN");
    let review_decision = node["reviewDecision"]
        .as_str()
        .and_then(crate::model::ReviewDecision::parse);
    let checks = check_contexts(node);
    let reviews = submitted_reviews(node);
    let requested_change_reviewers =
        if review_decision == Some(crate::model::ReviewDecision::ChangesRequested) {
            requested_change_reviewers(&reviews)
        } else {
            Vec::new()
        };
    let latest_commit = node["commits"]["nodes"]
        .as_array()
        .and_then(|nodes| nodes.iter().find(|node| !node.is_null()))
        .map(|node| &node["commit"]);
    let checks_state = latest_commit
        .and_then(|commit| commit["statusCheckRollup"]["state"].as_str())
        .map(str::to_string);
    let comment_count = node["comments"]["totalCount"].as_i64().unwrap_or(0)
        + node["reviewThreads"]["totalCount"].as_i64().unwrap_or(0);
    Some(PullRequestSummary {
        id,
        database_id: node["databaseId"].as_i64(),
        repository_name: node["repository"]["name"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        repository_name_with_owner: node["repository"]["nameWithOwner"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        number: node["number"].as_i64().unwrap_or(0),
        title: node["title"].as_str().unwrap_or("").to_string(),
        url: node["url"].as_str().unwrap_or("").to_string(),
        state,
        created_at: node["createdAt"].as_str().unwrap_or("").to_string(),
        updated_at: node["updatedAt"].as_str().unwrap_or("").to_string(),
        merged_at: node["mergedAt"].as_str().map(str::to_string),
        author_login: node["author"]["login"].as_str().map(str::to_string),
        branch_name: branch_name.clone(),
        head_sha: latest_commit
            .and_then(|commit| commit["oid"].as_str())
            .map(str::to_string),
        ticket_number: parse_ticket_key(&branch_name),
        comment_count,
        review_decision,
        approved: review_decision == Some(crate::model::ReviewDecision::Approved),
        has_conflicts: github_has_conflicts(mergeable, merge_state),
        is_behind: merge_state == "BEHIND",
        can_update_branch: can_update_branch_from_github(
            state,
            merge_state,
            node["viewerCanUpdateBranch"].as_bool().unwrap_or(false),
        ),
        can_be_merged: can_merge_from_github(state, mergeable, merge_state),
        merge_in_progress: false,
        has_active_actions,
        checks_state,
        is_draft: node["isDraft"].as_bool().unwrap_or(false),
        action_runs: failed_action_runs(&checks),
        requested_change_reviewers,
        has_pending_review_request: node["reviewRequests"]["totalCount"].as_i64().unwrap_or(0) > 0,
        review_thread_count: node["reviewThreads"]["totalCount"].as_i64().unwrap_or(0),
        comment_threads: comment_threads(node),
    })
}

fn submitted_reviews(node: &Value) -> Vec<SubmittedReview> {
    node["reviews"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|review| !review.is_null())
        .map(|review| SubmittedReview {
            state: review["state"].as_str().unwrap_or("").to_string(),
            submitted_at: review["submittedAt"].as_str().map(str::to_string),
            author_login: review["author"]["login"].as_str().map(str::to_string),
            author_id: review["author"]["id"].as_str().map(str::to_string),
        })
        .collect()
}

fn check_contexts(node: &Value) -> Vec<CheckContext> {
    let contexts = node["commits"]["nodes"]
        .as_array()
        .and_then(|nodes| nodes.iter().find(|node| !node.is_null()))
        .and_then(|node| node["commit"]["statusCheckRollup"]["contexts"]["nodes"].as_array());
    contexts
        .into_iter()
        .flatten()
        .filter(|context| !context.is_null())
        .map(|context| {
            let kind = context["__typename"].as_str().unwrap_or("").to_string();
            let name = if kind == "StatusContext" {
                context["context"].as_str()
            } else {
                context["name"].as_str()
            };
            let details_url = if kind == "StatusContext" {
                context["targetUrl"].as_str()
            } else {
                context["detailsUrl"].as_str()
            };
            CheckContext {
                kind,
                name: name.map(str::to_string),
                conclusion: context["conclusion"].as_str().map(str::to_string),
                state: context["state"].as_str().map(str::to_string),
                details_url: details_url.map(str::to_string),
            }
        })
        .collect()
}

fn comment_threads(node: &Value) -> Vec<CommentThread> {
    node["reviewThreads"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|thread| !thread.is_null())
        .map(|thread| CommentThread {
            id: thread["id"].as_str().unwrap_or("").to_string(),
            path: thread["path"].as_str().unwrap_or("").to_string(),
            line: thread["line"].as_i64(),
            is_resolved: thread["isResolved"].as_bool().unwrap_or(false),
            is_outdated: thread["isOutdated"].as_bool().unwrap_or(false),
            comments: thread["comments"]["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|comment| !comment.is_null())
                .map(|comment| ThreadComment {
                    id: comment["id"].as_str().unwrap_or("").to_string(),
                    url: comment["url"].as_str().unwrap_or("").to_string(),
                    body_text: comment["bodyText"].as_str().unwrap_or("").to_string(),
                    author_login: comment["author"]["login"].as_str().map(str::to_string),
                })
                .collect(),
        })
        .collect()
}

fn split_repository(repository_name_with_owner: &str) -> Option<(&str, &str)> {
    let mut parts = repository_name_with_owner.splitn(3, '/');
    let owner = parts.next().filter(|owner| !owner.is_empty())?;
    let repo = parts.next().filter(|repo| !repo.is_empty())?;
    Some((owner, repo))
}

fn encode_path_segment(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char)
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapped_pull_request_reads_branch_ticket_conflicts_and_failed_runs() {
        let node = json!({
            "__typename": "PullRequest",
            "id": "pull",
            "databaseId": 7,
            "number": 4,
            "title": "Fix ABC-1",
            "url": "https://github.com/acme/app/pull/4",
            "state": "OPEN",
            "createdAt": "2026-12-02T00:00:00Z",
            "updatedAt": "2026-12-02T00:00:00Z",
            "mergedAt": null,
            "isDraft": false,
            "headRefName": "feature/ABC-12-fix",
            "mergeable": "MERGEABLE",
            "mergeStateStatus": "BEHIND",
            "viewerCanUpdateBranch": true,
            "reviewDecision": "APPROVED",
            "repository": { "name": "app", "nameWithOwner": "acme/app" },
            "author": { "login": "gporrata" },
            "comments": { "totalCount": 1 },
            "reviews": { "nodes": [] },
            "reviewRequests": { "totalCount": 0 },
            "reviewThreads": { "totalCount": 2, "nodes": [] },
            "commits": {
                "nodes": [{
                    "commit": {
                        "oid": "abc",
                        "statusCheckRollup": {
                            "state": "FAILURE",
                            "contexts": {
                                "nodes": [{
                                    "__typename": "CheckRun",
                                    "name": "build",
                                    "conclusion": "FAILURE",
                                    "detailsUrl": "https://github.com/acme/app/actions/runs/42"
                                }]
                            }
                        }
                    }
                }]
            }
        });
        let pull_request = map_pull_request(&node, false).unwrap();
        assert_eq!(pull_request.ticket_number.as_deref(), Some("abc-12"));
        assert!(pull_request.is_behind);
        assert!(pull_request.can_update_branch);
        assert!(!pull_request.can_be_merged);
        assert_eq!(pull_request.comment_count, 3);
        assert_eq!(pull_request.action_runs.len(), 1);
        assert_eq!(pull_request.action_runs[0].id, 42);
        assert!(pull_request.approved);
    }
}
