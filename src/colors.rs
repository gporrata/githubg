#[derive(Clone, Copy)]
pub struct Palette {
    pub app_background: &'static str,
    pub surface: &'static str,
    pub surface_subtle: &'static str,
    pub surface_hover: &'static str,
    pub text: &'static str,
    pub text_strong: &'static str,
    pub muted: &'static str,
    pub border: &'static str,
    pub border_strong: &'static str,
    pub accent: &'static str,
    pub accent_text: &'static str,
    pub link: &'static str,
    pub danger: &'static str,
    pub warning: &'static str,
    pub shadow: &'static str,
    pub accent_ring: &'static str,
    pub warning_ring: &'static str,
}

pub const LIGHT_PALETTE: Palette = Palette {
    app_background: "#eef1f4",
    surface: "#ffffff",
    surface_subtle: "#f8fafc",
    surface_hover: "#eef6ff",
    text: "#20242b",
    text_strong: "#111827",
    muted: "#667085",
    border: "#d9dee5",
    border_strong: "#cbd5e1",
    accent: "#2f7d6d",
    accent_text: "#ffffff",
    link: "#2367a2",
    danger: "#b4232f",
    warning: "#d9a321",
    shadow: "#e6e8ec",
    accent_ring: "#cde0dc",
    warning_ring: "#f6e8c0",
};

pub const DARK_PALETTE: Palette = Palette {
    app_background: "#121820",
    surface: "#1b2430",
    surface_subtle: "#151d27",
    surface_hover: "#233143",
    text: "#d7dde7",
    text_strong: "#f4f7fb",
    muted: "#98a4b3",
    border: "#303b49",
    border_strong: "#465467",
    accent: "#4cae8b",
    accent_text: "#06140f",
    link: "#8fc7ff",
    danger: "#ff7a85",
    warning: "#f0bf4b",
    shadow: "#0b0f14",
    accent_ring: "#1e3c34",
    warning_ring: "#3a3218",
};

pub const SOLARIZED_PALETTE: Palette = Palette {
    app_background: "#f2eee3",
    surface: "#fffaf0",
    surface_subtle: "#f8f1df",
    surface_hover: "#e8f3f0",
    text: "#27383a",
    text_strong: "#173033",
    muted: "#6f7771",
    border: "#d9cfb7",
    border_strong: "#c8ba9f",
    accent: "#2d7f86",
    accent_text: "#ffffff",
    link: "#1f6c99",
    danger: "#b1454a",
    warning: "#b78318",
    shadow: "#e4dcc8",
    accent_ring: "#c9e0df",
    warning_ring: "#f0e2c0",
};

pub const MERGED_BORDER: &str = "#60a5fa";
pub const CONFLICT_BORDER: &str = "#c83f49";
pub const MERGEABLE_BORDER: &str = "#2f8d63";
pub const DRAFT_BORDER: &str = "#a6a6a6";
pub const MERGE_COMMIT: &str = "#2f6fed";
pub const REBASE_MERGE: &str = "#b45309";
pub const DISABLED_TEXT: &str = "#778190";
pub const DISABLED_BACKGROUND: &str = "#d8dee6";
pub const DISABLED_BORDER: &str = "#c9d1dc";
pub const STARTUP_BACKGROUND: &str = "#eef1f4";

pub fn hex_channels(color: &str) -> (u8, u8, u8, u8) {
    let digits = color.trim_start_matches('#');
    let value = u32::from_str_radix(digits, 16).unwrap_or(0);
    let red = ((value >> 16) & 0xff) as u8;
    let green = ((value >> 8) & 0xff) as u8;
    let blue = (value & 0xff) as u8;
    (red, green, blue, 255)
}

#[cfg(test)]
pub(crate) fn is_hex_color(color: &str) -> bool {
    let Some(digits) = color.strip_prefix('#') else {
        return false;
    };
    digits.len() == 6
        && digits
            .chars()
            .all(|character| character.is_ascii_hexdigit())
}

#[cfg(test)]
fn palette_colors(palette: Palette) -> [&'static str; 17] {
    [
        palette.app_background,
        palette.surface,
        palette.surface_subtle,
        palette.surface_hover,
        palette.text,
        palette.text_strong,
        palette.muted,
        palette.border,
        palette.border_strong,
        palette.accent,
        palette.accent_text,
        palette.link,
        palette.danger,
        palette.warning,
        palette.shadow,
        palette.accent_ring,
        palette.warning_ring,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_colors_use_six_digit_hex() {
        let colors = [
            MERGED_BORDER,
            CONFLICT_BORDER,
            MERGEABLE_BORDER,
            DRAFT_BORDER,
            MERGE_COMMIT,
            REBASE_MERGE,
            DISABLED_TEXT,
            DISABLED_BACKGROUND,
            DISABLED_BORDER,
            STARTUP_BACKGROUND,
        ];
        for color in colors {
            assert!(is_hex_color(color), "{color}");
        }
        for palette in [LIGHT_PALETTE, DARK_PALETTE, SOLARIZED_PALETTE] {
            for color in palette_colors(palette) {
                assert!(is_hex_color(color), "{color}");
            }
        }
    }
}
