//! Components for the *appearance* of a menu.
//!
//! Behaviour components (`TemperaMenuItem`, `HasSubMenu`, `SubMenuOf`,
//! `MenuRootMarker`, ...) live in `bevy_tempera_widgets::menu` and are re-exported
//! from [`super`]. What stays here are the markers the paint systems need to
//! answer "what colour should this be?" long after the spawn.

use bevy::prelude::*;

/// The row renders in the destructive style.
///
/// A *declaration*, not a colour: the paint system resolves it against
/// the live palette, so nothing here names a `Color`.
///
/// It has to exist as a component because a repaint has to be able to
/// answer "what colour should this label be?" long after the spawn that
/// first answered it. `MenuItemSpec::destructive` is a spawn argument
/// and is consumed there; the disabled case was already recoverable from
/// [`InteractionDisabled`](bevy::ui::InteractionDisabled), and
/// this is the same fact for the remaining branch.
#[derive(Component, Reflect)]
#[reflect(Component)]
pub struct DestructiveRow;

/// Text inside a menu row that follows the row's own foreground.
///
/// The label and the submenu arrow resolve to *different* colours from
/// the same row state, so they cannot share a marker: an arrow is always
/// `muted_foreground`, while a label is muted only when the row is
/// disabled. Marking the label specifically is what lets one system
/// paint both without re-deriving which child is which from the
/// hierarchy.
#[derive(Component, Reflect)]
#[reflect(Component)]
pub struct MenuItemLabel;

/// Text inside a menu row that is always `muted_foreground` — the
/// submenu arrow and the inline shortcut chord.
#[derive(Component, Reflect)]
#[reflect(Component)]
pub struct MenuItemMutedText;

/// The popover surface of a menu (root or submenu).
///
/// Both carry it: a submenu is a peer popup with the same chrome, and a
/// theme change reaches whichever are open.
///
/// Named for the *chrome*, not the menu: [`super::registry::MenuSurface`]
/// already means "which menu an item belongs to", which is a different
/// idea that happens to want the same word.
#[derive(Component, Reflect)]
#[reflect(Component)]
pub struct MenuPopoverSurface;

/// A separator rule between menu rows.
#[derive(Component, Reflect)]
#[reflect(Component)]
pub struct MenuSeparator;
