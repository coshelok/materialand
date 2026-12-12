//! Shared Material hierarchy for the Android-layout desktop shell.
//!
//! Material components use the 12/16/20 type and 12/24 spacing families.
//! Large touch targets remain independent of text density at Full HD.
use super::TextStyle;

pub(super) const CARD_RADIUS: f32 = 24.0;
pub(super) const CARD_GAP: f32 = 12.0;

pub(super) fn title() -> TextStyle {
    TextStyle {
        size: 20.0,
        line_height: 28.0,
        ..TextStyle::title_medium()
    }
}

pub(super) fn body() -> TextStyle {
    TextStyle {
        size: 16.0,
        line_height: 24.0,
        ..TextStyle::body_medium()
    }
}

pub(super) fn label() -> TextStyle {
    TextStyle {
        size: 14.0,
        line_height: 20.0,
        ..TextStyle::label_large()
    }
}
