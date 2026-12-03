use dioxus::prelude::*;

use crate::jira_rules::{
    description_label, format_story_points, jira_tone, sprint_label, JiraTone,
};
use crate::model::JiraTicket;

use super::actions::highlight_pull_request;
use super::session::Session;

#[component]
pub fn JiraTicketCard(session: Signal<Session>, ticket: JiraTicket) -> Element {
    let mut expanded = use_signal(|| false);
    let disclosure = if expanded() {
        "Collapse Jira ticket details"
    } else {
        "Expand Jira ticket details"
    };
    let tone_class = match jira_tone(&ticket.status) {
        JiraTone::Failed => "tone-failed",
        JiraTone::Done => "tone-done",
        JiraTone::Accent => "",
    };
    let card_class = format!("jira-card {tone_class}");
    let sprint = sprint_label(ticket.sprint.as_deref()).to_string();
    let points = format_story_points(ticket.points);
    let description = description_label(&ticket.description).to_string();
    let open_count = ticket.open_pull_requests.len();
    rsx! {
        article { class: "{card_class}",
            header { class: "pr-card-header",
                button {
                    class: "expand-button",
                    r#type: "button",
                    aria_label: "{disclosure}",
                    aria_expanded: if expanded() { "true" } else { "false" },
                    onclick: move |_| expanded.set(!expanded()),
                    if expanded() { "▾" } else { "▸" }
                }
                div { class: "jira-title-block",
                    h3 { "{ticket.summary}" }
                    div { class: "pr-meta-line",
                        span { "{ticket.key}" }
                        span { "{ticket.status}" }
                    }
                }
                a { href: "{ticket.url}", target: "_blank", rel: "noreferrer", "Jira" }
            }
            dl { class: "jira-facts",
                div { dt { "Sprint" } dd { "{sprint}" } }
                div { dt { "Points" } dd { "{points}" } }
                div { dt { "Open PRs" } dd { "{open_count}" } }
                div { dt { "Status" } dd { "{ticket.status}" } }
            }
            if expanded() {
                div { class: "jira-sections",
                    section {
                        h4 { "Description" }
                        p { "{description}" }
                    }
                    section {
                        h4 { "Open pull requests" }
                        if ticket.open_pull_requests.is_empty() {
                            p { "No open PRs linked." }
                        } else {
                            div { class: "jira-links",
                                for link in ticket.open_pull_requests.iter().cloned() {
                                    button {
                                        class: "jira-link-button",
                                        r#type: "button",
                                        key: "{link.id}",
                                        onclick: move |_| highlight_pull_request(session, link.id.clone()),
                                        "{link.repository_name_with_owner} #{link.number}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
