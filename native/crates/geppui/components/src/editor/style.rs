//! How a code editor looks: its monospace font and metrics, and its colours.
use gpui::{Hsla, SharedString, rgb, rgba};

use crate::theme::{Theme, ThemeName};

/// Colours of the editing surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorColors {
    pub background: Hsla,
    pub text: Hsla,
    pub gutter_background: Hsla,
    pub line_number: Hsla,
    pub active_line_number: Hsla,
    /// Fill of the caret's line while the selection is empty.
    pub current_line: Hsla,
    /// A 2px frame around the caret's line instead of (or with) the fill.
    pub current_line_border: Option<Hsla>,
    pub selection: Hsla,
    /// The selection while the editor is not focused.
    pub inactive_selection: Hsla,
    pub cursor: Hsla,
    pub scrollbar_thumb: Hsla,
    pub scrollbar_thumb_hover: Hsla,
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

impl EditorColors {
    /// From the GeppUI tokens of `theme`: the surface, its text, muted gutter numbers, a
    /// ring-tinted selection and the GeppUI scrollbar thumb.
    pub fn from_theme(theme: &Theme) -> Self {
        Self {
            background: theme.surface,
            text: theme.text,
            gutter_background: theme.surface,
            line_number: theme.breadcrumb_muted,
            active_line_number: theme.text_muted,
            current_line: theme.text.opacity(0.05),
            current_line_border: None,
            selection: theme.ring.opacity(0.3),
            inactive_selection: theme.text.opacity(0.1),
            cursor: theme.text,
            scrollbar_thumb: theme.scroll_thumb,
            scrollbar_thumb_hover: theme.scroll_thumb_hover,
        }
    }

    /// Monaco's built-in `vs` (light) and `vs-dark` palettes.
    pub fn monaco(name: ThemeName) -> Self {
        match name {
            ThemeName::Dark => Self {
                background: hex(0x1e1e1e),
                text: hex(0xd4d4d4),
                gutter_background: hex(0x1e1e1e),
                line_number: hex(0x858585),
                active_line_number: hex(0xc6c6c6),
                current_line: rgba(0x00000000).into(),
                current_line_border: Some(hex(0x282828)),
                selection: hex(0x264f78),
                inactive_selection: hex(0x3a3d41),
                cursor: hex(0xaeafad),
                scrollbar_thumb: rgba(0x79797966).into(),
                scrollbar_thumb_hover: rgba(0x646464b3).into(),
            },
            ThemeName::Light => Self {
                background: hex(0xfffffe),
                text: hex(0x000000),
                gutter_background: hex(0xfffffe),
                line_number: hex(0x237893),
                active_line_number: hex(0x0b216f),
                current_line: rgba(0x00000000).into(),
                current_line_border: Some(hex(0xeeeeee)),
                selection: hex(0xadd6ff),
                inactive_selection: hex(0xe5ebf1),
                cursor: hex(0x000000),
                scrollbar_thumb: rgba(0x64646466).into(),
                scrollbar_thumb_hover: rgba(0x646464b3).into(),
            },
        }
    }
}

/// Font, metrics and colours. Lengths are CSS pixels (the GeppUI zoom applies).
#[derive(Clone, Debug, PartialEq)]
pub struct EditorStyle {
    pub font_family: SharedString,
    pub font_fallbacks: Vec<String>,
    pub font_size: f32,
    pub line_height: f32,
    pub line_numbers: bool,
    /// Digits the number column always fits.
    pub min_number_digits: usize,
    /// Space before and after the number column.
    pub gutter_before: f32,
    pub gutter_after: f32,
    pub cursor_width: f32,
    pub vertical_scrollbar: f32,
    pub horizontal_scrollbar: f32,
    /// Fixed colours; `None` follows the GeppUI theme ([`EditorColors::from_theme`]).
    pub colors: Option<EditorColors>,
}

impl Default for EditorStyle {
    /// Monaco as the reference configures it: Consolas 14px, 19px lines (14 × 1.35), five
    /// number digits, a 2px caret and 14/12px scrollbars.
    fn default() -> Self {
        Self {
            font_family: "Consolas".into(),
            font_fallbacks: vec!["Cascadia Mono".into(), "Courier New".into()],
            font_size: 14.0,
            line_height: 19.0,
            line_numbers: true,
            min_number_digits: 5,
            gutter_before: 18.0,
            gutter_after: 26.0,
            cursor_width: 2.0,
            vertical_scrollbar: 14.0,
            horizontal_scrollbar: 12.0,
            colors: None,
        }
    }
}

impl EditorStyle {
    pub fn colors(&self, theme: &Theme) -> EditorColors {
        self.colors
            .unwrap_or_else(|| EditorColors::from_theme(theme))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_themes_give_distinct_readable_colours() {
        let (light, dark) = (
            EditorColors::from_theme(&Theme::light()),
            EditorColors::from_theme(&Theme::dark()),
        );
        assert_ne!(light, dark);
        for c in [light, dark] {
            assert_ne!(c.text, c.background);
            assert!(
                c.selection.a > 0.0 && c.selection.a < 1.0,
                "a translucent selection"
            );
        }
        assert_eq!(EditorStyle::default().line_height, 19.0);
        assert!(
            EditorColors::monaco(ThemeName::Dark)
                .current_line_border
                .is_some()
        );
    }
}
