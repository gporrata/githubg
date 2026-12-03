use base64::Engine;
use serde_json::{json, Value};

use crate::github::http;
use crate::jira_rules::{build_jira_tickets, requested_jira_fields};
use crate::model::{credential_key, jira_status_jql, normalize_site_url, JiraConnection};

pub fn prepare_jira_credentials(
    site_url: &str,
    email: &str,
    api_token: &str,
) -> Result<(String, String, String), String> {
    let site_url = normalize_site_url(site_url);
    let email = email.trim().to_string();
    let api_token = api_token.trim().to_string();
    if site_url.is_empty() {
        return Err("Enter a Jira URL.".to_string());
    }
    if email.is_empty() {
        return Err("Enter your Atlassian email.".to_string());
    }
    if api_token.is_empty() {
        return Err("Enter a Jira API token.".to_string());
    }
    let parsed = url::Url::parse(&site_url).map_err(|_| "Enter a valid Jira URL.".to_string())?;
    if parsed.scheme() != "https" {
        return Err("Enter a secure Jira URL that starts with https://.".to_string());
    }
    Ok((site_url, email, api_token))
}

pub fn jira_form_key(site_url: &str, email: &str, api_token: &str) -> String {
    credential_key(site_url, email, api_token)
}

pub async fn verify_jira_credentials(
    site_url: &str,
    email: &str,
    api_token: &str,
) -> Result<JiraConnection, String> {
    let (site_url, email, api_token) = prepare_jira_credentials(site_url, email, api_token)?;
    let tenant = fetch_json(
        &format!("{site_url}/_edge/tenant_info"),
        reqwest::Method::GET,
        None,
        None,
        "Unable to identify Jira site",
    )
    .await?;
    let cloud_id = tenant["cloudId"]
        .as_str()
        .filter(|cloud_id| !cloud_id.is_empty())
        .ok_or_else(|| {
            format!("Unable to identify Jira site: no cloudId returned for {site_url}.")
        })?;
    let connection = JiraConnection {
        site_url,
        email,
        api_token,
        cloud_id: cloud_id.to_string(),
    };
    let _user = fetch_json(
        &format!(
            "https://api.atlassian.com/ex/jira/{}/rest/api/3/myself",
            encode_path_segment(&connection.cloud_id)
        ),
        reqwest::Method::GET,
        Some(&basic_header(&connection.email, &connection.api_token)),
        None,
        "Unable to verify Jira access",
    )
    .await?;
    Ok(connection)
}

pub async fn load_jira_tickets(
    connection: &JiraConnection,
) -> Result<Vec<crate::model::JiraTicket>, String> {
    let auth = basic_header(&connection.email, &connection.api_token);
    let base = format!(
        "https://api.atlassian.com/ex/jira/{}",
        encode_path_segment(&connection.cloud_id)
    );
    let fields = fetch_json(
        &format!("{base}/rest/api/3/field"),
        reqwest::Method::GET,
        Some(&auth),
        None,
        "Unable to load Jira data",
    )
    .await?;
    let body = json!({
        "jql": format!(
            "assignee = currentUser() AND sprint in openSprints() AND status in ({}) ORDER BY Rank ASC",
            jira_status_jql()
        ),
        "fields": requested_jira_fields(&fields),
        "fieldsByKeys": true,
        "maxResults": 100,
    });
    let search = fetch_json(
        &format!("{base}/rest/api/3/search/jql"),
        reqwest::Method::POST,
        Some(&auth),
        Some(body),
        "Unable to load Jira data",
    )
    .await?;
    Ok(build_jira_tickets(
        &connection.site_url,
        &fields,
        &search["issues"],
    ))
}

fn basic_header(email: &str, api_token: &str) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(format!("{email}:{api_token}"));
    format!("Basic {encoded}")
}

async fn fetch_json(
    url: &str,
    method: reqwest::Method,
    authorization: Option<&str>,
    body: Option<Value>,
    error_prefix: &str,
) -> Result<Value, String> {
    let mut request = http()
        .request(method, url)
        .header("accept", "application/json");
    if let Some(authorization) = authorization {
        request = request.header("authorization", authorization);
    }
    if let Some(body) = body {
        request = request
            .header("content-type", "application/json")
            .json(&body);
    }
    let response = request
        .send()
        .await
        .map_err(|error| format!("{error_prefix}: {error}"))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|error| format!("{error_prefix}: {error}"))?;
    if !status.is_success() {
        return Err(format!(
            "{error_prefix}: {} {} {text}",
            status.as_u16(),
            status.canonical_reason().unwrap_or("")
        )
        .trim()
        .to_string());
    }
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|error| format!("{error_prefix}: {error}"))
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
    fn credential_checks_follow_the_empty_url_email_token_order() {
        assert_eq!(
            prepare_jira_credentials(" ", "a@b.co", "token").unwrap_err(),
            "Enter a Jira URL."
        );
        assert_eq!(
            prepare_jira_credentials("https://acme.atlassian.net", " ", "token").unwrap_err(),
            "Enter your Atlassian email."
        );
        assert_eq!(
            prepare_jira_credentials("https://acme.atlassian.net", "a@b.co", " ").unwrap_err(),
            "Enter a Jira API token."
        );
        assert_eq!(
            prepare_jira_credentials("not a url", "a@b.co", "token").unwrap_err(),
            "Enter a valid Jira URL."
        );
        assert_eq!(
            prepare_jira_credentials("http://acme.atlassian.net", "a@b.co", "token").unwrap_err(),
            "Enter a secure Jira URL that starts with https://."
        );
        let (site_url, email, token) =
            prepare_jira_credentials("https://acme.atlassian.net/", " a@b.co ", " token ").unwrap();
        assert_eq!(site_url, "https://acme.atlassian.net");
        assert_eq!(email, "a@b.co");
        assert_eq!(token, "token");
    }
}
