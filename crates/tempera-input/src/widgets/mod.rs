//! Integration between `tempera-input` commands/conditions and `tempera`
//! widgets (`TooltipShortcutFor`, command-backed menu registries, and
//! `From<Chord> for KbdChord`).

use bevy::prelude::*;

use crate::chord::Chord;

pub mod menu_registry;
pub mod tooltip;

pub use menu_registry::{
    AppMenuExt, Destructive, MenuDisabled, MenuItemMarker, MenuLabel, MenuOrder, MenuShortcut,
    MenuShortcutFor, MenuSurface, SeparatorBefore, VisibleWhen, child_item, collect_surface,
    menu_item, open_surface,
};
pub use tooltip::TooltipShortcutFor;

/// Convert a declarative [`Chord`] into a display-ready [`tempera::kbd::KbdChord`].
impl From<Chord> for tempera::kbd::KbdChord {
    fn from(chord: Chord) -> Self {
        Self::from_keys(chord.keys())
    }
}

/// Registers the `tempera-input` ↔ `tempera` widget integration systems
/// (currently `TooltipShortcutFor` resolution). Added automatically by
/// [`TemperaInputPlugin`](crate::TemperaInputPlugin) under the `widgets` feature.
#[derive(Default)]
pub struct TemperaInputWidgetsPlugin;

impl Plugin for TemperaInputWidgetsPlugin {
    fn build(&self, app: &mut App) {
        // Before the popup is built, so a command-tracking tooltip shows what
        // is bound now rather than at the previous hover.
        app.add_systems(
            Update,
            tooltip::resolve_command_shortcuts.before(tempera::tooltip::TooltipSystems::Open),
        );
    }
}
