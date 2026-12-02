use bevy::prelude::*;

/// Fired when the user dismisses a dialog by clicking the backdrop,
/// clicking the close button, or pressing Escape while the dialog is
/// visible. The `dialog` field is the dialog root entity (the one
/// carrying the [`super::components::Dialog`] component).
///
/// The dialog itself does **not** auto-hide on dismissal — consumers
/// own the visibility state (and any associated app-state). React to
/// this event by flipping your own state resource / the dialog
/// root's `Visibility::Hidden`.
///
/// An entity event targeting the dialog root: observe it on the dialog
/// (`commands.entity(dialog).observe(...)`) or globally with `On<DialogDismissed>`.
#[derive(EntityEvent, Debug, Clone, Copy, Reflect)]
#[reflect(Event)]
pub struct DialogDismissed {
    /// The dialog root that was dismissed.
    #[event_target]
    pub dialog: Entity,
}
