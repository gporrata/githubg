use dioxus::prelude::*;

#[derive(Clone, PartialEq)]
pub struct ActionChoice {
    pub value: String,
    pub label: &'static str,
    pub description: &'static str,
    pub swatch_class: &'static str,
}

#[component]
pub fn MultiStateButton(
    accessible_name: String,
    disabled: bool,
    busy: bool,
    busy_label: &'static str,
    choices: Vec<ActionChoice>,
    selected: String,
    on_select: EventHandler<String>,
    on_action: EventHandler<()>,
    show_merge_mark: bool,
) -> Element {
    let mut menu_open = use_signal(|| false);
    let current = choices
        .iter()
        .find(|choice| choice.value == selected)
        .cloned()
        .or_else(|| choices.first().cloned());
    let Some(current) = current else {
        return rsx! {};
    };
    let action_label = if busy { busy_label } else { current.label };
    let selector_name = format!("Select {accessible_name} mode");
    rsx! {
        div { class: "split",
            onkeydown: move |event| {
                if event.key() == Key::Escape {
                    menu_open.set(false);
                }
            },
            if menu_open() {
                button {
                    class: "menu-backdrop",
                    r#type: "button",
                    aria_label: "Close menu",
                    onclick: move |_| menu_open.set(false),
                }
            }
            button {
                class: if show_merge_mark { "action-button merge-action-button" } else { "action-button" },
                r#type: "button",
                aria_label: "{accessible_name}",
                disabled: disabled || busy,
                onclick: move |_| on_action.call(()),
                if show_merge_mark {
                    {render_merge_request_mark()}
                }
                if busy {
                    span { class: "spin" }
                }
                "{action_label}"
            }
            button {
                class: "icon-button",
                r#type: "button",
                aria_label: "{selector_name}",
                disabled: busy,
                onclick: move |_| menu_open.set(!menu_open()),
                "▾"
            }
            if menu_open() {
                div { class: "menu", role: "menu",
                    for choice in choices.iter().cloned() {
                        button {
                            class: "choice-button",
                            r#type: "button",
                            key: "{choice.value}",
                            onclick: move |_| {
                                let value = choice.value.clone();
                                on_select.call(value);
                                menu_open.set(false);
                            },
                            span { class: "swatch {choice.swatch_class}" }
                            span {
                                "{choice.label}"
                                small { "{choice.description}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn render_merge_request_mark() -> Element {
    rsx! {
        svg {
            class: "mark",
            view_box: "0 0 16 16",
            width: "16",
            height: "16",
            fill: "currentColor",
            path {
                fill_rule: "evenodd",
                d: "M10,0 L10,2.60002 C12.2108812,3.04881281 13.8920863,4.95644867 13.9950026,7.27443311 L14,7.5 L14,11.2676 C14.5978,11.6134 15,12.2597 15,13 C15,14.1046 14.1046,15 13,15 C11.8954,15 11,14.1046 11,13 C11,12.3166462 11.342703,11.713387 11.8656124,11.3526403 L12,11.2676 L12,7.5 C12,6.259091 11.246593,5.19415145 10.1722389,4.73766702 L10,4.67071 L10,7 L6,3.5 L10,0 Z M3,1 C4.10457,1 5,1.89543 5,3 C5,3.68333538 4.65729704,4.28663574 4.13438762,4.6473967 L4,4.73244 L4,11.2676 C4.5978,11.6134 5,12.2597 5,13 C5,14.1046 4.10457,15 3,15 C1.89543,15 1,14.1046 1,13 C1,12.3166462 1.34270296,11.713387 1.86561238,11.3526403 L2,11.2676 L2,4.73244 C1.4022,4.38663 1,3.74028 1,3 C1,1.89543 1.89543,1 3,1 Z",
            }
        }
    }
}
