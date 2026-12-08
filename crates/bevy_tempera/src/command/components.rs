use bevy::prelude::*;

use crate::kbd::KbdChord;

pub use bevy_tempera_widgets::command::{
    Command, CommandActivated, CommandEmpty, CommandGroup, CommandHidden, CommandInput,
    CommandItem, CommandItemSpec, CommandList, CommandQuery, CommandSection, MatchRanges,
};

/// `CommandItemSpec::shortcut` taking anything that converts to a [`KbdChord`]
/// (labels, `KeyCode`s). The spec itself is colour-free and holds the chord's
/// display segments.
pub trait CommandItemSpecExt {
    /// Optional keyboard shortcut shown right-aligned, kbd-style.
    #[must_use]
    fn shortcut(self, chord: impl Into<KbdChord>) -> Self;
}

impl CommandItemSpecExt for CommandItemSpec {
    fn shortcut(self, chord: impl Into<KbdChord>) -> Self {
        self.shortcut_segments(chord.into().0)
    }
}

/// Wraps the input row at the top of the palette (search icon + text
/// field). The text field itself is a tempera `TextInputNode` child.
#[derive(Component, Debug, Reflect)]
#[reflect(Component)]
pub struct CommandInputRow;

/// Marker on a section heading (the small grey label above each
/// group's items).
#[derive(Component, Debug, Reflect)]
#[reflect(Component)]
pub struct CommandGroupHeading;

/// The text of an item's label. Its text is the label, or, when the item has
/// [`MatchRanges`], empty with one [`TextSpan`] child per piece.
#[derive(Component, Debug, Reflect)]
#[reflect(Component)]
pub struct CommandItemLabel;

/// A [`TextSpan`] of a label that is one of its matched pieces: drawn bold.
#[derive(Component, Debug, Reflect)]
#[reflect(Component)]
pub struct CommandMatchSpan;
