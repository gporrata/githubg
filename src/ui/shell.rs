use std::sync::atomic::{AtomicBool, Ordering};

use dioxus::prelude::*;

use crate::instance;
use crate::jira_rules::attach_pull_requests;
use crate::model::{IconColor, ThemeId};
use crate::platform::{self, header_icon_source};

use super::actions::{
    disconnect_jira, refresh_jira_tickets, refresh_pull_requests, schedule_jira_verification,
    set_theme, start_loops,
};
use super::jira_card::JiraTicketCard;
use super::pull_request_card::PullRequestCard;
use super::session::{Session, VisibleTab};

static INITIAL_ICON: AtomicBool = AtomicBool::new(false);

pub fn render_app() -> Element {
    let mut session = use_signal(Session::default);
    use_effect(move || {
        spawn(async move {
            start_loops(session);
        });
    });
    let pending_icon = session.read().pending_icon;
    if let Some((color, open_count)) = pending_icon {
        platform::apply_status_icon(color, open_count);
        session.write().pending_icon = None;
    } else if !INITIAL_ICON.swap(true, Ordering::SeqCst) {
        platform::apply_status_icon(IconColor::White, 0);
    }
    if instance::take_focus_request() {
        platform::present_window();
    }
    let view = session.read().clone();
    let mut linked_tickets = view.jira_tickets.clone();
    attach_pull_requests(&mut linked_tickets, &view.pull_requests);
    let icon = header_icon_source();
    let refresh_disabled = match view.active_tab {
        VisibleTab::Jira => view.jira_refreshing || !view.jira_verified(),
        VisibleTab::OpenPullRequests => view.pull_refreshing,
    };
    let refresh_busy = match view.active_tab {
        VisibleTab::Jira => view.jira_refreshing,
        VisibleTab::OpenPullRequests => view.pull_refreshing,
    };
    let seconds = view.refresh_seconds();
    rsx! {
        div { class: "app-shell", "data-theme": "{view.theme.value()}",
            header { class: "top-bar",
                div { class: "brand-lockup",
                    img { class: "brand-icon", src: "{icon}", alt: "" }
                    h1 { "githubg" }
                }
                nav { class: "tabs", aria_label: "Main views",
                    button {
                        class: "tab-button",
                        r#type: "button",
                        aria_selected: if view.active_tab == VisibleTab::OpenPullRequests { "true" } else { "false" },
                        onclick: move |_| session.write().active_tab = VisibleTab::OpenPullRequests,
                        "Open PRs"
                    }
                    button {
                        class: "tab-button",
                        r#type: "button",
                        aria_selected: if view.active_tab == VisibleTab::Jira { "true" } else { "false" },
                        onclick: move |_| session.write().active_tab = VisibleTab::Jira,
                        "Jira"
                    }
                }
            }
            main { class: "content-region",
                div { class: "column",
                    if view.active_tab == VisibleTab::Jira {
                        section { aria_labelledby: "jira-heading",
                            div { class: "panel-header",
                                div {
                                    h2 { id: "jira-heading", "Jira" }
                                    p { class: "panel-subtitle", "{view.connection_subtitle()}" }
                                }
                                span { class: "count-pill", "{view.jira_tickets.len()}" }
                            }
                            {jira_body(session, &view, &linked_tickets)}
                        }
                    } else {
                        section { aria_labelledby: "open-prs-heading",
                            div { class: "panel-header",
                                h2 { id: "open-prs-heading", "Open PRs" }
                                span { class: "count-pill", "{view.pull_requests.len()}" }
                            }
                            {pull_request_body(session, &view)}
                        }
                    }
                }
            }
            footer { class: "footer-bar",
                div { class: "footer-actions",
                    button {
                        class: "icon-button",
                        r#type: "button",
                        title: "Refresh pull requests",
                        aria_label: "Refresh pull requests",
                        aria_busy: if refresh_busy { "true" } else { "false" },
                        disabled: refresh_disabled,
                        onclick: move |_| {
                            spawn(async move {
                                if session.read().active_tab == VisibleTab::Jira {
                                    refresh_jira_tickets(session).await;
                                } else {
                                    refresh_pull_requests(session).await;
                                }
                            });
                        },
                        if refresh_busy { span { class: "spin" } } else { span { class: "spin", style: "animation: none;" } }
                    }
                    span { class: "countdown", aria_label: "Seconds until next automatic refresh", "{seconds}" }
                }
                div { class: "footer-secondary-actions",
                    button {
                        class: "text-button",
                        r#type: "button",
                        title: "Settings",
                        aria_label: "Settings",
                        onclick: move |_| session.write().settings_open = true,
                        "Settings"
                    }
                    if view.stored_connection.is_some() {
                        button {
                            class: "text-button",
                            r#type: "button",
                            title: "Disconnect Jira",
                            aria_label: "Disconnect Jira",
                            onclick: move |_| disconnect_jira(session),
                            "Jira"
                        }
                    }
                }
            }
            if view.settings_open {
                div { class: "modal-backdrop", role: "presentation",
                    section { class: "modal", role: "dialog", aria_modal: "true", aria_labelledby: "settings-title",
                        header { class: "modal-header",
                            h2 { id: "settings-title", "Settings" }
                            button {
                                class: "text-button",
                                r#type: "button",
                                title: "Close settings",
                                aria_label: "Close settings",
                                onclick: move |_| session.write().settings_open = false,
                                "X"
                            }
                        }
                        label { class: "settings-field",
                            span { "Theme" }
                            select {
                                value: "{view.theme.value()}",
                                onchange: move |event| {
                                    if let Some(theme) = ThemeId::parse(&event.value()) {
                                        set_theme(session, theme);
                                    }
                                },
                                for theme in theme_choices() {
                                    option { value: "{theme.value()}", selected: theme == view.theme, "{theme.label()}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn pull_request_body(session: Signal<Session>, view: &Session) -> Element {
    if let Some(message) = view.pull_error.clone() {
        return rsx! { div { class: "empty-list error", "{message}" } };
    }
    if view.pull_initial_loading {
        return rsx! { div { class: "empty-list", "Loading pull requests." } };
    }
    if view.pull_requests.is_empty() {
        return rsx! { div { class: "empty-list", "No open PRs loaded." } };
    }
    rsx! {
        div { class: "card-list",
            for pull_request in view.pull_requests.iter().cloned() {
                PullRequestCard { key: "{pull_request.id}", session, pull_request }
            }
        }
    }
}

fn jira_body(
    session: Signal<Session>,
    view: &Session,
    tickets: &[crate::model::JiraTicket],
) -> Element {
    let mut children = Vec::new();
    if !view.jira_verified() {
        children.push(rsx! { {jira_form(session, view)} });
    }
    if !view.credentials_complete() {
        children.push(rsx! {
            div { class: "empty-list",
                div {
                    strong { "Jira is not connected." }
                    span { " Enter your Jira URL, email, and API token to verify access." }
                }
            }
        });
    } else if !view.jira_verified() {
        let heading = if view.jira_verifying {
            "Verifying Jira access."
        } else {
            "Jira is not connected."
        };
        let detail = if view.jira_form_error.is_some() {
            "Fix the token or account details above."
        } else {
            "Tickets will load after the token is verified."
        };
        children.push(rsx! {
            div { class: "empty-list",
                div {
                    strong { "{heading}" }
                    span { " {detail}" }
                }
            }
        });
    } else if let Some(message) = view.jira_error.clone() {
        children.push(rsx! { div { class: "empty-list error", "{message}" } });
    } else if view.jira_initial_loading {
        children.push(rsx! { div { class: "empty-list", "Loading Jira tickets." } });
    } else if tickets.is_empty() {
        children
            .push(rsx! { div { class: "empty-list", "No current-sprint Jira tickets loaded." } });
    } else {
        children.push(rsx! {
            div { class: "card-list",
                for ticket in tickets.iter().cloned() {
                    JiraTicketCard { key: "{ticket.id}", session, ticket }
                }
            }
        });
    }
    rsx! { {children.into_iter()} }
}

fn jira_form(mut session: Signal<Session>, view: &Session) -> Element {
    let site_url = view.site_url.clone();
    let email = view.email.clone();
    let api_token = view.api_token.clone();
    let error = view.jira_form_error.clone();
    let verifying = view.jira_verifying;
    rsx! {
        section { class: "jira-auth-panel",
            h3 { "Jira access" }
            p {
                a {
                    class: "text-link",
                    href: "https://id.atlassian.com/manage-profile/security/api-tokens",
                    target: "_blank",
                    rel: "noreferrer",
                    "Create an Atlassian token, then paste it here."
                }
            }
            div { class: "jira-scope-note",
                span { "Required scopes: use classic scopes only." }
                ul {
                    li { code { "read:jira-work" } }
                    li { code { "read:jira-user" } }
                }
            }
            div { class: "jira-auth-grid",
                label { class: "settings-field",
                    span { "Jira URL" }
                    input {
                        r#type: "url",
                        value: "{site_url}",
                        placeholder: "https://[your company].jira.com",
                        oninput: move |event| {
                            session.write().site_url = event.value();
                            schedule_jira_verification(session);
                        },
                    }
                }
                label { class: "settings-field",
                    span { "Email" }
                    input {
                        r#type: "email",
                        value: "{email}",
                        oninput: move |event| {
                            session.write().email = event.value();
                            schedule_jira_verification(session);
                        },
                    }
                }
                label { class: "settings-field",
                    span { "API token" }
                    span { class: "token-field",
                        input {
                            r#type: "password",
                            value: "{api_token}",
                            oninput: move |event| {
                                session.write().api_token = event.value();
                                schedule_jira_verification(session);
                            },
                        }
                        if verifying { span { class: "spin" } }
                    }
                    if let Some(message) = error {
                        span { class: "field-error", "{message}" }
                    }
                }
            }
        }
    }
}

fn theme_choices() -> [ThemeId; 5] {
    [
        ThemeId::System,
        ThemeId::Light,
        ThemeId::Dark,
        ThemeId::GithubDark,
        ThemeId::SolarizedLight,
    ]
}
