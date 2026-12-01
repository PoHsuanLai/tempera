use bevy::prelude::*;
use bevy::ui_widgets::RequestClose;

use super::components::{Dialog, DialogBackdrop, DialogCard, DialogTitle, DialogTitleBar};
use super::messages::DialogDismissed;
use crate::theme::ColorPalette;

/// Bridge Bevy's [`RequestClose`] entity event (emitted on barrier click,
/// Escape inside the modal, or close button click) into [`DialogDismissed`]
/// targeting the ancestor [`Dialog`] root.
pub(crate) fn on_request_close(
    on: On<RequestClose>,
    dialogs: Query<(), With<Dialog>>,
    parents: Query<&ChildOf>,
    mut writer: MessageWriter<DialogDismissed>,
) {
    let mut cur = on.source;
    loop {
        if dialogs.contains(cur) {
            writer.write(DialogDismissed { dialog: cur });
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
