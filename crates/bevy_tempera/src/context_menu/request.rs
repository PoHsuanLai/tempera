//! The request model is `bevy_tempera_widgets::menu`'s; the styled layer adds the
//! one builder that needs a styled type.

use bevy_tempera_widgets::menu::MenuItemSpec;

use crate::kbd::KbdChord;

/// Builds a [`MenuItemSpec`]'s shortcut from anything a [`KbdChord`] can be
/// made from (`KeyCode`, `"⌘S"`, `["⌘", "S"]`...).
///
/// A trait because `KbdChord` lives here and the spec does not; the spec's own
/// builder is [`MenuItemSpec::shortcut_chips`].
pub trait MenuItemShortcutExt {
    /// Show a shortcut chord beside the label.
    #[must_use]
    fn shortcut(self, chord: impl Into<KbdChord>) -> Self;
}

impl MenuItemShortcutExt for MenuItemSpec {
    fn shortcut(mut self, chord: impl Into<KbdChord>) -> Self {
        self.shortcut = Some(chord.into().0);
        self
    }
}
