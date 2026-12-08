//! Keeping the dialog's appearance in step with its state.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy_tempera::theme::ColorPalette;

use bevy::ui_widgets::SelectedTab;

use crate::node::{SettingsDialog, SettingsOpen, SettingsSidebar, SidebarEntry};
use crate::tab::{TabBody, TabId};

/// Show the selected tab's body and hide the rest.
///
/// The selection is the [`SelectedTab`] on the dialog's sidebar, resolved to a
/// [`TabId`] through the selected entry's [`SidebarEntry`]. A stale or missing
/// selection shows nothing, as Bevy treats it as no selection.
///
/// **Mutates `node.display` in place.** The implementation this replaces
/// inserted a whole new `Node` per tab, which silently clobbered any layout
/// a tab body had set for itself — one tab's `Overflow::scroll_y()` was
/// dead after the first switch, and nothing pointed at the cause.
///
/// `Display::None`, not `Visibility::Hidden`: a hidden body must measure
/// zero, or the scroll extent of the visible one is computed against the
/// sum of all of them.
///
/// Runs when a selection moved, a sidebar gained or lost entries, or a body
/// appeared (a body spawned after the dialog settled must still be hidden).
pub(crate) fn show_selected_body(
    sidebars: Query<(Entity, &SelectedTab), With<SettingsSidebar>>,
    entries: Query<&SidebarEntry>,
    parents: Query<&ChildOf>,
    dialogs: Query<(), With<SettingsDialog>>,
    children: Query<&Children>,
    mut bodies: Query<(&TabId, &mut Node), With<TabBody>>,
) {
    for (sidebar, selection) in &sidebars {
        let selected: Option<&TabId> = selection
            .0
            .and_then(|entry| entries.get(entry).ok())
            .map(|entry| &entry.0);
        let Some(dialog) = parents
            .iter_ancestors(sidebar)
            .find(|e| dialogs.contains(*e))
        else {
            continue;
        };
        for entity in children.iter_descendants(dialog) {
            let Ok((id, mut node)) = bodies.get_mut(entity) else {
                continue;
            };
            let want = if selected == Some(id) {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != want {
                node.display = want;
            }
        }
    }
}

/// Run condition for [`show_selected_body`].
pub(crate) fn bodies_need_sync(
    moved: Query<
        (),
        (
            With<SettingsSidebar>,
            Or<(Changed<SelectedTab>, Changed<Children>)>,
        ),
    >,
    added: Query<(), Added<TabBody>>,
) -> bool {
    !moved.is_empty() || !added.is_empty()
}

/// Paint the sidebar entries: the selected one in the accent, a hovered one
/// muted, the rest clear, with the label following.
///
/// Reads the selection straight from the entry's parent sidebar
/// ([`SelectedTab`]) rather than Bevy's derived `Selected` marker, which is
/// written in `PostUpdate` and would lag a click by a frame. Compares before
/// writing.
pub(crate) fn repaint_sidebar(
    palette: Res<ColorPalette>,
    sidebars: Query<(&SelectedTab, &Children), With<SettingsSidebar>>,
    mut entries: Query<(&Hovered, &mut BackgroundColor, Option<&Children>), With<SidebarEntry>>,
    mut texts: Query<&mut TextColor>,
) {
    for (selection, kids) in &sidebars {
        for entry in kids.iter() {
            let Ok((hovered, mut bg, entry_children)) = entries.get_mut(entry) else {
                continue;
            };
            let selected = selection.0 == Some(entry);
            let want_bg = match (selected, hovered.get()) {
                (true, _) => palette.accent,
                (false, true) => palette.muted,
                (false, false) => Color::NONE,
            };
            if bg.0 != want_bg {
                bg.0 = want_bg;
            }
            let fg = if selected {
                palette.accent_foreground
            } else {
                palette.muted_foreground
            };
            for kid in entry_children.into_iter().flat_map(|c| c.iter()) {
                if let Ok(mut color) = texts.get_mut(kid)
                    && color.0 != fg
                {
                    color.0 = fg;
                }
            }
        }
    }
}

/// Run condition for [`repaint_sidebar`]: the theme moved, a selection moved,
/// an entry appeared, or a pointer entered or left one. Scoped to sidebar
/// entries so a hover elsewhere repaints nothing.
pub(crate) fn sidebar_needs_repaint(
    palette: Res<ColorPalette>,
    selection: Query<(), (With<SettingsSidebar>, Changed<SelectedTab>)>,
    entries: Query<
        (),
        (
            With<SidebarEntry>,
            Or<(Added<SidebarEntry>, Changed<Hovered>)>,
        ),
    >,
) -> bool {
    palette.is_changed() || !selection.is_empty() || !entries.is_empty()
}

/// Mirror [`SettingsOpen`] onto the dialog root's `Visibility`.
///
/// This crate never *sets* `SettingsOpen` — see the crate docs. It only
/// reflects it, so a host that drives the flag from a menu, a keybind or a
/// command gets the same behaviour without this crate knowing which.
pub(crate) fn sync_visibility(
    mut dialogs: Query<
        (&SettingsOpen, &mut Visibility),
        (With<SettingsDialog>, Changed<SettingsOpen>),
    >,
) {
    for (open, mut visibility) in &mut dialogs {
        *visibility = if open.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// Repaint the sidebar's own surface — its fill and its dividing rule.
///
/// Separate from [`repaint_sidebar`], which paints the *entries*. The entries
/// change on tab selection and hover; the surface changes only when the theme
/// does, so folding them together would run the hierarchy walk on every hover
/// to repaint two values that could not have moved.
///
/// tempera's dialog repaints its own backdrop and card. This is the one
/// surface that belongs to this crate rather than to the dialog, so it is the
/// one the dialog cannot reach.
pub(crate) fn repaint_sidebar_surface(
    palette: Res<ColorPalette>,
    mut sidebars: Query<(&mut BackgroundColor, &mut BorderColor), With<SettingsSidebar>>,
) {
    for (mut bg, mut border) in &mut sidebars {
        if bg.0 != palette.background {
            bg.0 = palette.background;
        }
        // `UiRect::right` at spawn, so only that edge is drawn — but the
        // colour is set on all four, and re-setting all four keeps this
        // agreeing with the spawn site rather than quietly differing from it.
        let want = BorderColor::all(palette.border);
        if *border != want {
            *border = want;
        }
    }
}
