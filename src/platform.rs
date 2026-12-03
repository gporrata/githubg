use std::sync::OnceLock;

use base64::Engine;
use chrono::Datelike;

use crate::colors::hex_channels;
use crate::model::IconColor;

pub fn header_icon_source() -> &'static str {
    static SOURCE: OnceLock<String> = OnceLock::new();
    SOURCE
        .get_or_init(|| {
            let encoded = base64::engine::general_purpose::STANDARD
                .encode(include_bytes!("../assets/icon-white.png"));
            format!("data:image/png;base64,{encoded}")
        })
        .as_str()
}

pub fn apply_status_icon(color: IconColor, open_count: usize) {
    if let Some(icon) = cached_window_icon(color) {
        dioxus::desktop::window().set_window_icon(Some(icon));
    }
    #[cfg(target_os = "macos")]
    macos::apply_dock_icon(icon_png(color), open_count);
}

pub fn open_external_url(url: &str) {
    let _ = open::that(url);
}

pub async fn copy_text_to_clipboard(text: &str) -> bool {
    let encoded = serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_string());
    let script = format!(
        "(async function() {{ var value = {encoded}; try {{ if (navigator.clipboard && navigator.clipboard.writeText) {{ await navigator.clipboard.writeText(value); return true; }} }} catch (error) {{}} var area = document.createElement('textarea'); area.value = value; area.setAttribute('readonly', ''); area.style.position = 'fixed'; area.style.left = '-9999px'; document.body.appendChild(area); area.focus(); area.select(); var copied = document.execCommand('copy'); area.remove(); return copied; }})()"
    );
    dioxus::document::eval(&script)
        .join()
        .await
        .unwrap_or(false)
}

pub fn present_window() {
    let desktop = dioxus::desktop::window();
    if desktop.is_minimized() {
        desktop.set_minimized(false);
    }
    desktop.set_visible(true);
    desktop.set_focus();
}

pub fn format_created_date(value: &str) -> String {
    #[cfg(target_os = "macos")]
    if let Some(formatted) = macos::format_medium_date(value) {
        return formatted;
    }
    format_english_date(value)
}

pub fn format_english_date(value: &str) -> String {
    let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(value) else {
        return value.to_string();
    };
    let local = parsed.with_timezone(&chrono::Local);
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][local.month0() as usize];
    format!("{month} {}, {}", local.day(), local.year())
}

pub fn startup_background() -> (u8, u8, u8, u8) {
    hex_channels(crate::colors::STARTUP_BACKGROUND)
}

fn icon_png(color: IconColor) -> &'static [u8] {
    match color {
        IconColor::Red => include_bytes!("../assets/icon-red.png"),
        IconColor::Green => include_bytes!("../assets/icon-green.png"),
        IconColor::LightBlue => include_bytes!("../assets/icon-light-blue.png"),
        IconColor::Yellow => include_bytes!("../assets/icon-yellow.png"),
        IconColor::Grey => include_bytes!("../assets/icon-grey.png"),
        IconColor::White => include_bytes!("../assets/icon-white.png"),
    }
}

fn cached_window_icon(color: IconColor) -> Option<dioxus::desktop::tao::window::Icon> {
    dioxus::desktop::icon_from_memory(icon_png(color)).ok()
}

#[cfg(target_os = "macos")]
#[allow(unexpected_cfgs)]
mod macos {
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_void};

    use objc::runtime::Object;
    use objc::{class, msg_send, sel, sel_impl};

    extern "C" {
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(pool: *mut c_void);
    }

    pub fn apply_dock_icon(bytes: &[u8], open_count: usize) {
        let pool = unsafe { objc_autoreleasePoolPush() };
        unsafe {
            let png_object: *mut Object =
                msg_send![class!(NSData), dataWithBytes: bytes.as_ptr() length: bytes.len()];
            let image: *mut Object = msg_send![class!(NSImage), alloc];
            let image: *mut Object = msg_send![image, initWithData: png_object];
            let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
            let _: () = msg_send![app, setApplicationIconImage: image];
            let tile: *mut Object = msg_send![app, dockTile];
            if open_count == 0 {
                let _: () = msg_send![tile, setBadgeLabel: std::ptr::null::<Object>()];
            } else {
                let label = CString::new(open_count.to_string())
                    .unwrap_or_else(|_| CString::new("").unwrap());
                let text: *mut Object =
                    msg_send![class!(NSString), stringWithUTF8String: label.as_ptr()];
                let _: () = msg_send![tile, setBadgeLabel: text];
            }
        }
        unsafe { objc_autoreleasePoolPop(pool) };
    }

    pub fn format_medium_date(value: &str) -> Option<String> {
        let parsed = chrono::DateTime::parse_from_rfc3339(value).ok()?;
        let pool = unsafe { objc_autoreleasePoolPush() };
        let formatted = unsafe {
            let formatter: *mut Object = msg_send![class!(NSDateFormatter), alloc];
            let formatter: *mut Object = msg_send![formatter, init];
            let _: () = msg_send![formatter, setDateStyle: 2usize];
            let _: () = msg_send![formatter, setTimeStyle: 0usize];
            let date: *mut Object =
                msg_send![class!(NSDate), dateWithTimeIntervalSince1970: parsed.timestamp() as f64];
            let text: *mut Object = msg_send![formatter, stringFromDate: date];
            let pointer: *const c_char = msg_send![text, UTF8String];
            if pointer.is_null() {
                None
            } else {
                Some(CStr::from_ptr(pointer).to_string_lossy().into_owned())
            }
        };
        unsafe { objc_autoreleasePoolPop(pool) };
        formatted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_created_date_uses_a_short_month() {
        assert_eq!(
            format_english_date("2026-12-02T15:04:05Z").contains("Dec"),
            true
        );
    }
}
