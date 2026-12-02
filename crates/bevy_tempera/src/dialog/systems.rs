use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::ui_widgets::RequestClose;

use super::components::{Dialog, DialogCard};
use super::messages::DialogDismissed;

/// Bridge Bevy's [`RequestClose`] entity event (emitted on barrier click,
/// Escape inside the modal, or close button click) into a [`DialogDismissed`] entity event
/// targeting the ancestor [`Dialog`] root.
pub(crate) fn on_request_close(
    mut on: On<RequestClose>,
    dialogs: Query<(), With<Dialog>>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    let mut cur = on.source;
    loop {
        if dialogs.contains(cur) {
            commands.trigger(DialogDismissed { dialog: cur });
            // `RequestClose` propagates and this is a global observer, so it
            // would run again at every ancestor and trigger once per hop.
            on.propagate(false);
            return;
        }
        let Ok(parent) = parents.get(cur) else {
            return;
        };
        cur = parent.parent();
    }
}

/// Move keyboard focus into a dialog's card when the dialog is spawned
/// visible or becomes visible.
///
/// Bevy's `ModalDialog` closes on Escape only when focus is inside the dialog.
/// Its own spawn-time focus grab is deferred and fires even for a hidden
/// dialog, so a dialog that is opened later by flipping `Visibility` would
/// otherwise leave focus wherever it was and Escape would do nothing.
pub(crate) fn focus_dialog_on_show(
    dialogs: Query<
        (Entity, &Visibility, &Children),
        (With<Dialog>, Or<(Added<Dialog>, Changed<Visibility>)>),
    >,
    cards: Query<(), With<DialogCard>>,
    parents: Query<&ChildOf>,
    mut focus: ResMut<InputFocus>,
) {
    for (root, visibility, children) in &dialogs {
        if *visibility == Visibility::Hidden {
            continue;
        }
        let inside = focus
            .get()
            .is_some_and(|f| f == root || parents.iter_ancestors(f).any(|a| a == root));
        if inside {
            continue;
        }
        if let Some(card) = children.iter().find(|c| cards.contains(*c)) {
            focus.set(card, FocusCause::Navigated);
        }
    }
}
