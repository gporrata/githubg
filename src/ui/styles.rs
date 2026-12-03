use crate::colors::{
    Palette, CONFLICT_BORDER, DARK_PALETTE, DISABLED_BACKGROUND, DISABLED_BORDER, DISABLED_TEXT,
    DRAFT_BORDER, LIGHT_PALETTE, MERGEABLE_BORDER, MERGED_BORDER, MERGE_COMMIT, REBASE_MERGE,
    SOLARIZED_PALETTE,
};

pub fn stylesheet() -> String {
    let mut css = String::new();
    css.push_str(&palette_block(
        ":root, .app-shell[data-theme=\"light\"], .app-shell[data-theme=\"system\"]",
        LIGHT_PALETTE,
    ));
    css.push_str(&palette_block(
        ".app-shell[data-theme=\"dark\"], .app-shell[data-theme=\"github-dark\"]",
        DARK_PALETTE,
    ));
    css.push_str(&palette_block(
        ".app-shell[data-theme=\"solarized-light\"]",
        SOLARIZED_PALETTE,
    ));
    css.push_str("@media (prefers-color-scheme: dark) {");
    css.push_str(&palette_block(
        ".app-shell[data-theme=\"system\"]",
        DARK_PALETTE,
    ));
    css.push_str("body { background: ");
    css.push_str(DARK_PALETTE.app_background);
    css.push_str("; } }");
    css.push_str(&tone_rules());
    css.push_str(LAYOUT);
    css
}

fn palette_block(selector: &str, palette: Palette) -> String {
    format!(
        "{selector} {{ --app: {app}; --surface: {surface}; --subtle: {subtle}; --hover: {hover}; --text: {text}; --strong: {strong}; --muted: {muted}; --border: {border}; --border-strong: {border_strong}; --accent: {accent}; --accent-text: {accent_text}; --link: {link}; --danger: {danger}; --warning: {warning}; --shadow: {shadow}; --accent-ring: {accent_ring}; --warning-ring: {warning_ring}; }}",
        app = palette.app_background,
        surface = palette.surface,
        subtle = palette.surface_subtle,
        hover = palette.surface_hover,
        text = palette.text,
        strong = palette.text_strong,
        muted = palette.muted,
        border = palette.border,
        border_strong = palette.border_strong,
        accent = palette.accent,
        accent_text = palette.accent_text,
        link = palette.link,
        danger = palette.danger,
        warning = palette.warning,
        shadow = palette.shadow,
        accent_ring = palette.accent_ring,
        warning_ring = palette.warning_ring,
    )
}

fn tone_rules() -> String {
    format!(
        ".tone-merged {{ --tone: {merged}; }} .tone-conflict {{ --tone: {conflict}; }} .tone-mergeable {{ --tone: {mergeable}; }} .tone-warning {{ --tone: var(--warning); }} .pr-card.draft {{ border-left-color: {draft}; }} .jira-card {{ --tone: var(--accent); }} .jira-card.tone-failed {{ --tone: {conflict}; }} .jira-card.tone-done {{ --tone: {merged}; }} .swatch-merge {{ background: {merge_commit}; }} .swatch-rebase {{ background: {rebase}; }} button:disabled {{ color: {disabled_text}; background: {disabled_background}; border-color: {disabled_border}; }} body {{ background: {startup}; }}",
        merged = MERGED_BORDER,
        conflict = CONFLICT_BORDER,
        mergeable = MERGEABLE_BORDER,
        draft = DRAFT_BORDER,
        merge_commit = MERGE_COMMIT,
        rebase = REBASE_MERGE,
        disabled_text = DISABLED_TEXT,
        disabled_background = DISABLED_BACKGROUND,
        disabled_border = DISABLED_BORDER,
        startup = LIGHT_PALETTE.app_background,
    )
}

const LAYOUT: &str = r#"
html, body, [id="main"] { height: 100%; margin: 0; }
body { color: var(--text); }
.app-shell { height: 100%; display: grid; grid-template-rows: 72px minmax(0, 1fr) 56px; background: var(--app); color: var(--text); font-family: Inter, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; -webkit-font-smoothing: antialiased; }
.top-bar, .footer-bar { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 0 20px; background: var(--subtle); border-color: var(--border); }
.top-bar { border-bottom: 1px solid var(--border); }
.footer-bar { border-top: 1px solid var(--border); }
.brand-lockup, .tabs, .footer-actions, .footer-secondary-actions, .pr-card-header, .pr-meta-line, .thread-heading, .merge-row, .jira-links { display: flex; align-items: center; gap: 12px; }
.brand-icon { width: 30px; height: 30px; }
.brand-lockup h1, .panel-header h2, .pr-title-block h3, .jira-title-block h3 { margin: 0; color: var(--strong); font-size: 16px; }
.tabs { height: 100%; }
.tab-button, .icon-button, .text-button, .choice-button, .review-request-button, .jira-link-button { font: inherit; }
.tab-button { height: 100%; color: var(--muted); background: var(--subtle); border: 0; border-bottom: 3px solid var(--subtle); padding: 0 14px; }
.tab-button[aria-selected="true"] { color: var(--strong); background: var(--surface); border-bottom-color: var(--accent); }
.content-region { overflow: auto; padding: 18px 20px; }
.column { max-width: 1180px; margin: 0 auto; }
.panel-header { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 16px; }
.panel-subtitle, .pr-meta-line, .countdown, .field-help { color: var(--muted); }
.count-pill { color: var(--accent-text); background: var(--accent); border-radius: 999px; padding: 2px 10px; font-variant-numeric: tabular-nums; }
.card-list { display: grid; gap: 12px; }
.pr-card, .jira-card, .menu, .empty-list { border-radius: 8px; }
.pr-card, .jira-card { background: var(--surface); border: 1px solid var(--border); border-left: 5px solid var(--tone); box-shadow: 0 1px 2px var(--shadow); padding: 14px 16px; }
.pr-card.highlighted { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-ring); }
.pr-card.running { border-color: var(--warning); box-shadow: 0 0 0 3px var(--warning-ring); animation: pulse 1.4s ease-in-out infinite; }
.empty-list { min-height: 180px; display: grid; place-items: center; text-align: center; border: 1px dashed var(--border); background: var(--surface); padding: 24px; }
.empty-list.error { color: var(--danger); border-color: var(--danger); }
.pr-facts, .jira-facts { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px; margin: 12px 0 0; }
.pr-facts dt, .jira-facts dt { color: var(--muted); font-size: 11px; letter-spacing: 0.04em; text-transform: uppercase; }
.pr-facts dd, .jira-facts dd { margin: 4px 0 0; }
.pr-title-block, .jira-title-block { min-width: 0; flex: 1; }
.pr-card-header a, .thread-heading a, .jira-link-button, .text-link { color: var(--link); }
.icon-button, .expand-button, .choice-button, .review-request-button, .jira-link-button, .text-button { border: 1px solid var(--border); background: var(--surface); color: var(--text); border-radius: 8px; }
.expand-button, .icon-button { width: 36px; height: 36px; display: grid; place-items: center; }
.pr-link-actions { display: flex; align-items: center; gap: 4px; flex: none; }
.pr-link-actions .icon-button { width: 32px; height: 32px; padding: 0; --mark-cut: var(--surface); }
.pr-link-actions .icon-button:hover { background: var(--hover); --mark-cut: var(--hover); }
.pr-link-actions .mark { width: 18px; height: 18px; display: block; }
.thread-toggle { font: inherit; display: inline-flex; align-items: center; gap: 4px; height: 30px; padding: 0 4px; color: var(--muted); background: transparent; border: 0; border-radius: 6px; cursor: pointer; }
.thread-toggle:hover { background: var(--hover); }
.thread-toggle .caret { width: 18px; height: 18px; display: block; flex: none; }
.thread-count { font-variant-numeric: tabular-nums; font-size: 13px; line-height: 1; }
.review-request-button, .choice-button, .jira-link-button, .text-button { padding: 8px 12px; }
.update-branch-button, .merge-action-button { font-size: 13.5px; }
.update-branch-button { display: inline-flex; align-items: center; gap: 8px; color: var(--surface); background: var(--text); border-color: var(--text); }
.update-branch-button:hover, .update-branch-button:disabled { color: var(--surface); background: var(--text); border-color: var(--text); }
.update-branch-button:hover { background: var(--strong); border-color: var(--strong); }
.update-branch-button .mark { width: 16px; height: 16px; display: block; flex: none; color: var(--surface); background: var(--text); }
.update-branch-button:hover .mark { color: var(--surface); background: var(--strong); }
.primary-button, .action-button { color: var(--accent-text); background: var(--accent); border: 1px solid var(--accent); border-radius: 8px; padding: 8px 12px; }
.merge-action-button { display: inline-flex; align-items: center; gap: 8px; }
.merge-action-button .mark { width: 16px; height: 16px; display: block; flex: none; }
.split { position: relative; display: flex; }
.menu-backdrop { position: fixed; inset: 0; background: none; border: 0; padding: 0; z-index: 2; }
.menu { position: absolute; right: 0; bottom: calc(100% + 8px); z-index: 3; width: 320px; background: var(--surface); border: 1px solid var(--border-strong); box-shadow: 0 8px 24px var(--shadow); padding: 8px; display: grid; gap: 8px; }
.choice-button { display: grid; grid-template-columns: 12px 1fr; gap: 8px; text-align: left; }
.choice-button small { color: var(--muted); }
.swatch { width: 12px; height: 12px; border-radius: 999px; }
.swatch-accent { background: var(--accent); }
.swatch-danger { background: var(--danger); }
.field-error, .action-error { color: var(--danger); }
.thread-list, .jira-sections { display: grid; gap: 12px; margin-top: 14px; }
.thread-row { border-top: 1px solid var(--border); padding-top: 10px; }
.modal-backdrop { position: fixed; inset: 0; display: grid; place-items: center; padding: 20px; background: none; z-index: 4; }
.modal { width: min(560px, 100%); background: var(--surface); color: var(--text); border: 1px solid var(--border); border-radius: 8px; box-shadow: 0 12px 32px var(--shadow); padding: 20px; display: grid; gap: 16px; }
.modal-header, .settings-field, .jira-auth-grid { display: grid; gap: 8px; }
.modal-header { grid-template-columns: 1fr auto; align-items: center; }
.settings-field input, .settings-field select, .jira-auth-grid input { font: inherit; color: var(--text); background: var(--surface); border: 1px solid var(--border-strong); border-radius: 8px; padding: 8px 10px; }
.jira-auth-panel, .jira-scope-note { display: grid; gap: 8px; margin-bottom: 16px; }
.token-field { display: flex; align-items: center; gap: 8px; }
.countdown { font-variant-numeric: tabular-nums; min-width: 2ch; }
.spin { width: 14px; height: 14px; border: 2px solid var(--muted); border-top-color: var(--accent); border-radius: 999px; animation: spin 0.8s linear infinite; display: inline-block; }
.spin-mark { animation: spin 0.8s linear infinite; transform-origin: center; }
@keyframes spin { to { transform: rotate(360deg); } }
@keyframes pulse { 50% { box-shadow: 0 0 0 6px var(--warning-ring); } }
@media (prefers-reduced-motion: reduce) { .pr-card.running, .spin, .spin-mark { animation: none; } }
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colors::is_hex_color;

    #[test]
    fn stylesheet_colors_are_six_digit_hex_constants() {
        let css = stylesheet();
        assert!(!css.to_ascii_lowercase().contains("rgb"));
        assert!(!css.to_ascii_lowercase().contains("hsl"));
        let characters: Vec<char> = css.chars().collect();
        let mut index = 0;
        while index < characters.len() {
            if characters[index] == '#' {
                let digits: String = characters
                    .iter()
                    .skip(index + 1)
                    .take_while(|character| character.is_ascii_hexdigit())
                    .collect();
                assert_eq!(digits.len(), 6, "#{digits}");
                assert!(is_hex_color(&format!("#{digits}")));
                index += 1 + digits.len();
                continue;
            }
            index += 1;
        }
    }

    #[test]
    fn jira_cards_take_their_left_border_from_the_status_tone() {
        let css = stylesheet();
        assert!(css.contains(".jira-card { --tone: var(--accent); }"));
        assert!(css.contains(".jira-card.tone-failed { --tone: #c83f49; }"));
        assert!(css.contains(".jira-card.tone-done { --tone: #60a5fa; }"));
        assert!(css.contains("border-left: 5px solid var(--tone)"));
        assert!(!css.contains(".jira-card { border-left-color"));
    }

    #[test]
    fn update_and_merge_share_the_averaged_label_size() {
        let css = stylesheet();
        assert!(css.contains(".update-branch-button, .merge-action-button { font-size: 13.5px; }"));
    }
}
