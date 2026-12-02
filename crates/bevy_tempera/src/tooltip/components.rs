use bevy::prelude::*;

use crate::kbd::KbdChord;
use crate::tooltip::Tooltip;

/// How a tooltip looks. Optional on the anchor, beside [`Tooltip`]; absent
/// means the defaults.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub struct TooltipStyle {
    /// Widest the popup box may be, in logical pixels. The label does not wrap
    /// (it would wrap at the anchor's width, not this), so text longer than this
    /// overflows the box; break long text with `\n`.
    pub max_width: f32,
    /// Whether to draw the small triangle pointing at the anchor.
    pub show_arrow: bool,
}

impl Default for TooltipStyle {
    fn default() -> Self {
        Self {
            max_width: 300.0,
            show_arrow: true,
        }
    }
}

impl TooltipStyle {
    /// Sets the maximum popup width.
    #[must_use]
    pub fn max_width(mut self, w: f32) -> Self {
        self.max_width = w;
        self
    }

    /// Hides the pointing arrow.
    #[must_use]
    pub fn no_arrow(mut self) -> Self {
        self.show_arrow = false;
        self
    }
}

/// Builds a [`Tooltip`]'s shortcut from anything a [`KbdChord`] can be made
/// from (`KeyCode`, `["⌘", "S"]`, ...).
pub trait TooltipShortcutExt {
    /// Show a shortcut chord alongside the tooltip label.
    #[must_use]
    fn shortcut(self, chord: impl Into<KbdChord>) -> Self;
}

impl TooltipShortcutExt for Tooltip {
    fn shortcut(mut self, chord: impl Into<KbdChord>) -> Self {
        self.shortcut = Some(chord.into().0);
        self
    }
}

/// Marker on the arrow triangle child of a popup.
#[derive(Component, Default, Debug, Reflect)]
#[reflect(Component)]
pub struct TooltipArrow;
