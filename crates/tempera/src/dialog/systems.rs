use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::ui_widgets::RequestClose;

use super::components::{Dialog, DialogBackdrop, DialogCard, DialogTitle, DialogTitleBar};
use super::messages::DialogDismissed;
use crate::theme::ColorPalette;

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

/// Repaint every dialog surface from the current palette.
///
/// The dialog paints five things at spawn — the backdrop's scrim, the card's
/// fill and border, the title row's rule, and the title's text — and a value
/// written once at spawn cannot follow a theme change. A dialog opened before
/// the user switched theme stayed in the old one for the life of the dialog,
/// which for a settings dialog is the *entire* time they are choosing a theme.
///
/// Split across four queries rather than one hierarchy walk because each
/// surface has its own marker and its own target component; walking from the
/// root would have to re-derive which node is which, and that is what the
/// markers already answer.
///
/// Each write compares first, so the frames where nothing moved cost a handful
/// of `Color` comparisons and mark nothing changed — the same bargain every
/// other repaint system in this crate makes, and the reason this can run
/// unfiltered under a run condition rather than on a `Changed` filter. A
/// palette swap makes every dialog stale at once, which is not a fact about
/// any single entity and so cannot be expressed as a query filter.
pub(crate) fn repaint_dialog_surfaces(
    palette: Res<ColorPalette>,
    mut backdrops: Query<&mut BackgroundColor, (With<DialogBackdrop>, Without<DialogCard>)>,
    mut cards: Query<(&mut BackgroundColor, &mut BorderColor), With<DialogCard>>,
    mut title_bars: Query<&mut BorderColor, (With<DialogTitleBar>, Without<DialogCard>)>,
    mut titles: Query<&mut TextColor, With<DialogTitle>>,
) {
    for mut bg in &mut backdrops {
        if bg.0 != palette.scrim {
            bg.0 = palette.scrim;
        }
    }
    for (mut bg, mut border) in &mut cards {
        if bg.0 != palette.card {
            bg.0 = palette.card;
        }
        let want = BorderColor::all(palette.border);
        if *border != want {
            *border = want;
        }
    }
    for mut border in &mut title_bars {
        let want = BorderColor::all(palette.border);
        if *border != want {
            *border = want;
        }
    }
    for mut color in &mut titles {
        if color.0 != palette.foreground {
            color.0 = palette.foreground;
        }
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
