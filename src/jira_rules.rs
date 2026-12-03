use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, NaiveDate};
use serde_json::Value;

use crate::model::{
    JiraPullRequestLink, JiraTicket, PullRequestState, PullRequestSummary, SprintSummary,
};
use crate::pull_request_rules::pull_request_link_matches;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JiraTone {
    Failed,
    Done,
    Accent,
}

pub fn jira_tone(status: &str) -> JiraTone {
    match status {
        "Failed Validation" => JiraTone::Failed,
        "Done" => JiraTone::Done,
        _ => JiraTone::Accent,
    }
}

pub fn format_story_points(points: Option<f64>) -> String {
    match points {
        None => "Unknown".to_string(),
        Some(value) if value.fract() == 0.0 => format!("{}", value as i64),
        Some(value) => format!("{value}"),
    }
}

pub fn sprint_label(sprint: Option<&str>) -> &str {
    match sprint {
        Some(name) if !name.is_empty() => name,
        _ => "Current",
    }
}

pub fn description_label(description: &str) -> &str {
    if description.trim().is_empty() {
        "No description."
    } else {
        description
    }
}

pub fn build_jira_tickets(site_url: &str, fields: &Value, issues: &Value) -> Vec<JiraTicket> {
    let field_list = fields.as_array().map(Vec::as_slice).unwrap_or(&[]);
    let sprint_field_id = find_sprint_field_id(field_list);
    let point_field_ids = find_point_field_ids(field_list);
    let mapped_issues: Vec<MappedIssue> = issues
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .map(|issue| {
            map_issue(
                issue,
                site_url,
                sprint_field_id.as_deref(),
                &point_field_ids,
            )
        })
        .collect();
    let current_sprint_name = select_current_sprint_name(&mapped_issues);
    mapped_issues
        .into_iter()
        .filter(|issue| should_show_issue(issue, current_sprint_name.as_deref()))
        .map(|issue| JiraTicket {
            id: issue.id,
            key: issue.key,
            summary: issue.summary,
            description: issue.description,
            url: issue.url,
            status: issue.status,
            sprint: current_sprint_name.clone().or(issue.sprint),
            points: issue.points,
            open_pull_requests: Vec::new(),
        })
        .collect()
}

pub fn attach_pull_requests(tickets: &mut [JiraTicket], pull_requests: &[PullRequestSummary]) {
    let candidates: Vec<&PullRequestSummary> = pull_requests
        .iter()
        .filter(|pull_request| {
            pull_request.state == PullRequestState::Open && pull_request.ticket_number.is_some()
        })
        .collect();
    for ticket in tickets {
        let mut seen_ids = BTreeSet::new();
        ticket.open_pull_requests.clear();
        for pull_request in &candidates {
            if !seen_ids.insert(pull_request.id.clone()) {
                continue;
            }
            if !pull_request_link_matches(pull_request, &ticket.key) {
                continue;
            }
            ticket.open_pull_requests.push(JiraPullRequestLink {
                id: pull_request.id.clone(),
                title: pull_request.title.clone(),
                number: pull_request.number,
                repository_name_with_owner: pull_request.repository_name_with_owner.clone(),
                url: pull_request.url.clone(),
            });
        }
    }
}

pub fn requested_jira_fields(fields: &Value) -> Vec<String> {
    let field_list = fields.as_array().map(Vec::as_slice).unwrap_or(&[]);
    let mut requested = vec![
        "summary".to_string(),
        "description".to_string(),
        "status".to_string(),
    ];
    if let Some(sprint_field_id) = find_sprint_field_id(field_list) {
        requested.push(sprint_field_id);
    }
    requested.extend(find_point_field_ids(field_list));
    requested
}

struct MappedIssue {
    id: String,
    key: String,
    summary: String,
    description: String,
    url: String,
    status: String,
    sprint: Option<String>,
    sprints: Vec<SprintSummary>,
    points: Option<f64>,
}

fn map_issue(
    issue: &Value,
    site_url: &str,
    sprint_field_id: Option<&str>,
    point_field_ids: &[String],
) -> MappedIssue {
    let key = issue["key"].as_str().unwrap_or("").to_string();
    let fields = &issue["fields"];
    let sprints = sprint_field_id
        .and_then(|field_id| fields.get(field_id))
        .map(extract_sprint_summaries)
        .unwrap_or_default();
    let summary = fields["summary"].as_str().unwrap_or(&key).to_string();
    let status = fields["status"]["name"]
        .as_str()
        .unwrap_or("Unknown")
        .to_string();
    MappedIssue {
        id: issue["id"].as_str().unwrap_or(&key).to_string(),
        key: key.clone(),
        summary,
        description: extract_document_text(&fields["description"]),
        url: format!("{site_url}/browse/{key}"),
        status,
        sprint: extract_sprint_name(&sprints),
        sprints,
        points: extract_points_from_fields(fields, point_field_ids),
    }
}

fn normalize_field_name(name: &str) -> String {
    let mut collapsed = String::new();
    let mut pending_space = false;
    for character in name.trim().chars() {
        if character.is_whitespace() {
            pending_space = !collapsed.is_empty();
            continue;
        }
        if pending_space {
            collapsed.push(' ');
            pending_space = false;
        }
        collapsed.extend(character.to_lowercase());
    }
    collapsed
}

fn find_sprint_field_id(fields: &[Value]) -> Option<String> {
    fields.iter().find_map(|field| {
        let name = field["name"].as_str().unwrap_or("");
        if normalize_field_name(name) == "sprint" {
            field["id"].as_str().map(str::to_string)
        } else {
            None
        }
    })
}

fn find_point_field_ids(fields: &[Value]) -> Vec<String> {
    fields
        .iter()
        .filter(|field| {
            let name = normalize_field_name(field["name"].as_str().unwrap_or(""));
            let custom = field["schema"]["custom"].as_str().unwrap_or("");
            name == "story points"
                || is_story_point_estimate(&name)
                || (name.contains("story point") && custom.contains("float"))
        })
        .filter_map(|field| field["id"].as_str().map(str::to_string))
        .collect()
}

fn is_story_point_estimate(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("story point") else {
        return false;
    };
    let rest = rest.strip_prefix('s').unwrap_or(rest);
    rest == " estimate"
}

pub fn extract_document_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Object(object) => {
            if let Some(text) = object.get("text").and_then(Value::as_str) {
                return text.to_string();
            }
            if let Some(content) = object.get("content").and_then(Value::as_array) {
                return content
                    .iter()
                    .map(extract_document_text)
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
            }
            String::new()
        }
        _ => String::new(),
    }
}

fn extract_points(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64().filter(|points| points.is_finite()),
        Value::String(text) if !text.trim().is_empty() => text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|points| points.is_finite()),
        Value::Object(object) => object.get("value").and_then(extract_points),
        _ => None,
    }
}

fn extract_points_from_fields(fields: &Value, field_ids: &[String]) -> Option<f64> {
    field_ids
        .iter()
        .find_map(|field_id| fields.get(field_id).and_then(extract_points))
}

fn extract_sprint_summaries(value: &Value) -> Vec<SprintSummary> {
    match value {
        Value::Array(values) => values.iter().flat_map(extract_sprint_summaries).collect(),
        Value::String(text) => parse_legacy_sprint(text).into_iter().collect(),
        Value::Object(_) => {
            let Some(name) = value.get("name").and_then(Value::as_str) else {
                return Vec::new();
            };
            if name.is_empty() {
                return Vec::new();
            }
            vec![SprintSummary {
                id: json_i64(value.get("id")),
                name: name.to_string(),
                state: value
                    .get("state")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                start_date: value
                    .get("startDate")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                end_date: value
                    .get("endDate")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            }]
        }
        _ => Vec::new(),
    }
}

fn parse_legacy_sprint(value: &str) -> Option<SprintSummary> {
    let name = extract_legacy_value(value, "name")?;
    if name.is_empty() {
        return None;
    }
    let id = extract_legacy_value(value, "id").and_then(|id| id.parse::<i64>().ok());
    Some(SprintSummary {
        id,
        name,
        state: extract_legacy_value(value, "state"),
        start_date: extract_legacy_value(value, "startDate"),
        end_date: extract_legacy_value(value, "endDate"),
    })
}

fn extract_legacy_value(value: &str, property: &str) -> Option<String> {
    let needle = format!("{property}=");
    let mut rest = value;
    while let Some(index) = rest.find(&needle) {
        let boundary_ok = index == 0
            || matches!(
                rest.as_bytes().get(index - 1).copied(),
                Some(b',' | b'[' | b' ')
            );
        if boundary_ok {
            let tail = &rest[index + needle.len()..];
            let end = tail.find([',', ']']).unwrap_or(tail.len());
            if end > 0 {
                return Some(tail[..end].to_string());
            }
        }
        rest = &rest[index + needle.len()..];
    }
    None
}

fn json_i64(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|number| number as i64)),
        Value::String(text) => text.parse::<i64>().ok(),
        _ => None,
    }
}

fn is_active_sprint(sprint: &SprintSummary) -> bool {
    sprint
        .state
        .as_deref()
        .is_some_and(|state| state.eq_ignore_ascii_case("active"))
}

fn extract_sprint_name(sprints: &[SprintSummary]) -> Option<String> {
    sprints
        .iter()
        .find(|sprint| is_active_sprint(sprint))
        .or_else(|| sprints.last())
        .map(|sprint| sprint.name.clone())
}

fn parse_jira_date(value: &str) -> Option<i64> {
    if let Ok(date) = DateTime::parse_from_rfc3339(value) {
        return Some(date.timestamp_millis());
    }
    let date = NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()?;
    Some(date.and_hms_opt(0, 0, 0)?.and_utc().timestamp_millis())
}

fn sprint_recency_time(sprint: &SprintSummary) -> Option<i64> {
    sprint
        .end_date
        .as_deref()
        .and_then(parse_jira_date)
        .or_else(|| sprint.start_date.as_deref().and_then(parse_jira_date))
}

fn last_integer(value: &str) -> Option<i64> {
    let mut digits = String::new();
    let mut last = None;
    for character in value.chars() {
        if character.is_ascii_digit() {
            digits.push(character);
        } else if !digits.is_empty() {
            last = digits.parse().ok();
            digits.clear();
        }
    }
    if !digits.is_empty() {
        last = digits.parse().ok();
    }
    last
}

fn compare_optional_i64(left: Option<i64>, right: Option<i64>) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(left), Some(right)) => left.cmp(&right),
    }
}

fn compare_sprint_recency(left: &SprintSummary, right: &SprintSummary) -> Ordering {
    let date_order = compare_optional_i64(sprint_recency_time(left), sprint_recency_time(right));
    if date_order != Ordering::Equal {
        return date_order;
    }
    let id_order = compare_optional_i64(left.id, right.id);
    if id_order != Ordering::Equal {
        return id_order;
    }
    let number_order = compare_optional_i64(last_integer(&left.name), last_integer(&right.name));
    if number_order != Ordering::Equal {
        return number_order;
    }
    left.name.cmp(&right.name)
}

fn select_current_sprint_name(issues: &[MappedIssue]) -> Option<String> {
    let mut active_sprints_by_name = BTreeMap::<String, SprintSummary>::new();
    for issue in issues {
        for sprint in issue
            .sprints
            .iter()
            .filter(|sprint| is_active_sprint(sprint))
        {
            match active_sprints_by_name.get(&sprint.name) {
                Some(existing) if compare_sprint_recency(existing, sprint) != Ordering::Less => {}
                _ => {
                    active_sprints_by_name.insert(sprint.name.clone(), sprint.clone());
                }
            }
        }
    }
    let mut active_sprints: Vec<_> = active_sprints_by_name.into_values().collect();
    active_sprints.sort_by(compare_sprint_recency);
    active_sprints.pop().map(|sprint| sprint.name)
}

fn should_show_issue(issue: &MappedIssue, current_sprint_name: Option<&str>) -> bool {
    if let Some(current_sprint_name) = current_sprint_name {
        if !issue
            .sprints
            .iter()
            .any(|sprint| sprint.name == current_sprint_name)
        {
            return false;
        }
    }
    if issue.status != "Done" {
        return true;
    }
    match current_sprint_name {
        Some(current_sprint_name) => issue
            .sprints
            .iter()
            .any(|sprint| sprint.name == current_sprint_name && is_active_sprint(sprint)),
        None => issue.sprints.iter().any(is_active_sprint),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::sample_pull_request;
    use serde_json::json;

    #[test]
    fn document_text_joins_nested_strings() {
        let document = json!({
            "type": "doc",
            "content": [{
                "type": "paragraph",
                "content": [
                    { "type": "text", "text": "Hello" },
                    { "type": "text", "text": "world" }
                ]
            }]
        });
        assert_eq!(extract_document_text(&document), "Hello world");
        assert_eq!(description_label("  "), "No description.");
    }

    #[test]
    fn story_points_read_the_first_finite_value() {
        let fields = json!([
            { "id": "customfield_1", "name": "Story point estimate" },
            {
                "id": "customfield_2",
                "name": "Story Points",
                "schema": { "custom": "com.atlassian.jira.plugin.system.customfieldtypes:float" }
            }
        ]);
        let issues = json!([{
            "id": "100",
            "key": "ABC-1",
            "fields": {
                "summary": "Write the client",
                "description": { "text": "Details" },
                "status": { "name": "In Progress" },
                "customfield_1": { "value": "nope" },
                "customfield_2": { "value": 3 }
            }
        }]);
        let tickets = build_jira_tickets("https://acme.atlassian.net", &fields, &issues);
        assert_eq!(tickets.len(), 1);
        assert_eq!(tickets[0].points, Some(3.0));
        assert_eq!(format_story_points(tickets[0].points), "3");
        assert_eq!(tickets[0].url, "https://acme.atlassian.net/browse/ABC-1");
    }

    #[test]
    fn current_sprint_keeps_the_later_active_sprint_and_filters_done() {
        let fields = json!([{ "id": "customfield_sprint", "name": "Sprint" }]);
        let issues = json!([
            {
                "id": "1",
                "key": "ABC-1",
                "fields": {
                    "summary": "Active work",
                    "status": { "name": "Ready" },
                    "customfield_sprint": [{
                        "id": 1,
                        "name": "Sprint 1",
                        "state": "active",
                        "endDate": "2026-01-01T00:00:00.000Z"
                    }]
                }
            },
            {
                "id": "2",
                "key": "ABC-2",
                "fields": {
                    "summary": "Later sprint",
                    "status": { "name": "Done" },
                    "customfield_sprint": "com.atlassian.greenhopper.service.sprint.Sprint@1[id=2,name=Sprint 2,state=active,startDate=2026-02-01T00:00:00.000Z,endDate=2026-02-14T00:00:00.000Z]"
                }
            },
            {
                "id": "3",
                "key": "ABC-3",
                "fields": {
                    "summary": "Done earlier",
                    "status": { "name": "Done" },
                    "customfield_sprint": [{
                        "id": 1,
                        "name": "Sprint 1",
                        "state": "active",
                        "endDate": "2026-01-01T00:00:00.000Z"
                    }]
                }
            }
        ]);
        let tickets = build_jira_tickets("https://acme.atlassian.net", &fields, &issues);
        assert_eq!(tickets.len(), 1);
        assert_eq!(tickets[0].key, "ABC-2");
        assert_eq!(tickets[0].sprint.as_deref(), Some("Sprint 2"));
        assert_eq!(jira_tone(&tickets[0].status), JiraTone::Done);
    }

    #[test]
    fn open_pull_request_links_include_shorter_keys_inside_longer_keys() {
        let ticket = JiraTicket {
            id: "1".to_string(),
            key: "ABC-1".to_string(),
            summary: "Work".to_string(),
            description: String::new(),
            url: "https://acme.atlassian.net/browse/ABC-1".to_string(),
            status: "Ready".to_string(),
            sprint: None,
            points: None,
            open_pull_requests: Vec::new(),
        };
        let mut linked = sample_pull_request();
        linked.ticket_number = Some("abc-12".to_string());
        linked.branch_name = "feature/abc-12-fix".to_string();
        let mut merged = sample_pull_request();
        merged.id = "merged".to_string();
        merged.state = PullRequestState::Merged;
        merged.ticket_number = Some("abc-1".to_string());
        let mut untitled = sample_pull_request();
        untitled.id = "plain".to_string();
        untitled.ticket_number = None;
        untitled.branch_name = "misc".to_string();
        untitled.title = "mentions abc-1".to_string();
        let mut tickets = vec![ticket];
        attach_pull_requests(&mut tickets, &[linked, merged, untitled]);
        assert_eq!(tickets[0].open_pull_requests.len(), 1);
        assert_eq!(tickets[0].open_pull_requests[0].id, "pull-request");
    }
}
