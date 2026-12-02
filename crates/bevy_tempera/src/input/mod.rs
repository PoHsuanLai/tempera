//! Integration between `bevy_tempera_input` commands/conditions and tempera's
//! styled widgets: [`TooltipShortcutFor`], command-backed menu registries
//! ([`MenuShortcutFor`], [`VisibleWhen`]) and `From<Chord> for KbdChord`.
//!
//! Behind the `input` feature, which is the only thing that makes `bevy_tempera`
//! depend on `bevy_tempera_input`. The dependency points one way: `bevy_tempera_input`
//! (commands, chords, `When`; no UI) knows nothing about widgets, and this
//! module is where the two meet. It replaces `bevy_tempera_input`'s old `widgets`
//! feature.
//!
//! [`TemperaInputWidgetsPlugin`] is part of [`TemperaPlugins`](crate::TemperaPlugins)
//! when the feature is on; add it yourself if you add widget plugins one by
//! one.

use bevy::prelude::*;
use bevy_tempera_input::Chord;

pub mod menu_registry;
pub mod tooltip;

pub use menu_registry::{
    AppMenuExt, Destructive, MenuDisabled, MenuItemMarker, MenuLabel, MenuOrder, MenuShortcut,
    MenuShortcutFor, MenuSurface, SeparatorBefore, VisibleWhen, child_item, collect_surface,
    menu_item, open_surface,
};
pub use tooltip::TooltipShortcutFor;

/// Convert a declarative [`Chord`] into a display-ready [`KbdChord`](crate::kbd::KbdChord).
impl From<Chord> for crate::kbd::KbdChord {
    fn from(chord: Chord) -> Self {
        Self::from_keys(chord.keys())
    }
}

/// Registers the `bevy_tempera_input` / `bevy_tempera` widget integration: resolves
/// [`TooltipShortcutFor`] before the tooltip popup is built, and registers the
/// menu-registry types for reflection.
///
/// Not added by `TemperaInputPlugin` any more (that crate cannot see tempera);
/// it is in [`TemperaPlugins`](crate::TemperaPlugins) under the `input`
/// feature.
#[derive(Default)]
pub struct TemperaInputWidgetsPlugin;

impl Plugin for TemperaInputWidgetsPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<crate::kbd::KbdChord>()
            .register_type::<MenuSurface>()
            .register_type::<MenuLabel>()
            .register_type::<MenuOrder>()
            .register_type::<Destructive>()
            .register_type::<SeparatorBefore>()
            .register_type::<MenuShortcut>()
            .register_type::<MenuShortcutFor>()
            .register_type::<MenuDisabled>()
            .register_type::<MenuItemMarker>()
            .register_type::<TooltipShortcutFor>();

        // Before the popup is built, so a command-tracking tooltip shows what
        // is bound now rather than at the previous hover.
        app.add_systems(
            Update,
            tooltip::resolve_command_shortcuts.before(crate::tooltip::TooltipSystems::Open),
        );
    }
}
