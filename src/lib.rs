mod auth;
mod colors;
mod github;
mod instance;
mod jira;
mod jira_rules;
mod model;
mod platform;
mod pull_request_rules;
mod store;
mod ui;

pub fn start() {
    match instance::claim_instance() {
        Ok(true) => {}
        Ok(false) => std::process::exit(0),
        Err(()) => {
            auth::show_startup_failure(
                "githubg could not start because an unexpected startup error occurred.",
            );
            std::process::exit(1);
        }
    }
    let token = match auth::read_github_token() {
        Ok(token) => token,
        Err(message) => {
            auth::show_startup_failure(&message);
            std::process::exit(1);
        }
    };
    let http = match github::build_http_client() {
        Ok(http) => http,
        Err(message) => {
            auth::show_startup_failure(&message);
            std::process::exit(1);
        }
    };
    let store = match store::LocalStore::open() {
        Ok(store) => store,
        Err(_) => {
            auth::show_startup_failure(
                "githubg could not start because an unexpected startup error occurred.",
            );
            std::process::exit(1);
        }
    };
    github::install(http, token, store);
    ui::launch();
}
