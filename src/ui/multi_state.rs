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
                class: "action-button",
                r#type: "button",
                aria_label: "{accessible_name}",
                disabled: disabled || busy,
                onclick: move |_| on_action.call(()),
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
