//! Community themes for the Big Screen interface.
//!
//! A theme is data, not code: colors, corner radius, tile size and
//! an optional background image. Themes are validated before use so
//! a broken or unreadable theme can never brick the interface, and
//! text contrast is checked against the background.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub author: String,
    /// "#rrggbb" colors.
    pub background: String,
    pub surface: String,
    pub text: String,
    pub accent: String,
    pub corner_radius_px: u32,
    /// Tile width in px at 1080p; scaled by the UI.
    pub tile_width_px: u32,
    pub background_image: Option<String>,
}

fn parse_hex(color: &str) -> Option<(u8, u8, u8)> {
    let hex = color.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    Some((
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ))
}

fn luminance((r, g, b): (u8, u8, u8)) -> f32 {
    let channel = |c: u8| {
        let v = f32::from(c) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// WCAG contrast ratio between two "#rrggbb" colors (1.0..21.0).
pub fn contrast_ratio(a: &str, b: &str) -> Option<f32> {
    let (la, lb) = (luminance(parse_hex(a)?), luminance(parse_hex(b)?));
    let (light, dark) = if la > lb { (la, lb) } else { (lb, la) };
    Some((light + 0.05) / (dark + 0.05))
}

impl Theme {
    /// Problems that would make this theme unusable or unreadable.
    pub fn validate(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for (label, color) in [
            ("background", &self.background),
            ("surface", &self.surface),
            ("text", &self.text),
            ("accent", &self.accent),
        ] {
            if parse_hex(color).is_none() {
                problems.push(format!("{label} is not a #rrggbb color"));
            }
        }
        if let Some(ratio) = contrast_ratio(&self.text, &self.background) {
            if ratio < 4.5 {
                problems.push(format!(
                    "text/background contrast {ratio:.1} is below 4.5 (unreadable)"
                ));
            }
        }
        if !(120..=480).contains(&self.tile_width_px) {
            problems.push("tile width outside 120..480 px".to_string());
        }
        problems
    }

    pub fn css_variables(&self) -> String {
        format!(
            ":root {{ --bg: {}; --surface: {}; --text: {}; --accent: {}; \
             --radius: {}px; --tile-width: {}px; }}",
            self.background,
            self.surface,
            self.text,
            self.accent,
            self.corner_radius_px,
            self.tile_width_px
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(text: &str, background: &str) -> Theme {
        Theme {
            name: "Midnight".into(),
            author: "community".into(),
            background: background.into(),
            surface: "#1a1d29".into(),
            text: text.into(),
            accent: "#7c5cff".into(),
            corner_radius_px: 12,
            tile_width_px: 220,
            background_image: None,
        }
    }

    #[test]
    fn readable_theme_validates() {
        assert!(theme("#ffffff", "#10121c").validate().is_empty());
        assert!(contrast_ratio("#ffffff", "#000000").unwrap() > 20.0);
    }

    #[test]
    fn unreadable_theme_is_rejected() {
        let problems = theme("#777777", "#888888").validate();
        assert!(problems.iter().any(|p| p.contains("contrast")));
    }
}
