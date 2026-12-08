//! Right-click context menu — bevy_ui-based.
//!
//! Built on `bevy::ui_widgets::menu` (focus, keyboard navigation, click
//! activation, focus-loss dismissal) and [`bevy::ui_widgets::popover`]
//! (placement). The behaviour Bevy lacks — open at a point, dismissal by an
//! outside press, submenus, accessibility — is `bevy_tempera_widgets::menu`,
//! re-exported here so existing paths keep working. This module is the
//! appearance: it reacts to [`MenuLevelOpened`] by dressing the empty popup
//! (surface, rows, labels, shortcut chips) and keeps it painted on theme and
//! hover changes.
//!
//! # Placement
//!
//! A menu opens at a cursor position. `bevy_tempera_widgets` spawns a zero-size
//! anchor there, as a UI root of the request's render target, with the popup
//! as its child and a `Popover` list of below-start, below-end, above-start,
//! above-end. It opens right and down, and flips left and up at the window
//! edges. There is no window query and no height estimate. Submenus are
//! `Popover` children of their row, right of it and falling back to the left.
//!
//! # Opening a menu
//!
//! ```ignore
//! use bevy_tempera::context_menu::{MenuItemSpec, OpenContextMenu, MenuRequest};
//!
//! fn on_right_click(mut writer: MessageWriter<OpenContextMenu>) {
//!     writer.write(OpenContextMenu(MenuRequest::new(
//!         Vec2::new(120.0, 80.0),
//!         vec![
//!             MenuItemSpec::new("rename").label("Rename"),
//!             MenuItemSpec::new("delete").label("Delete").destructive(),
//!         ],
//!     )));
//! }
//! ```
//!
//! # Receiving a click
//!
//! ```ignore
//! // `MenuItemActivated` is an entity event on the activated row; observe it
//! // globally (as here) or on the row.
//! fn on_activate(ev: On<MenuItemActivated>) {
//!     match ev.id.as_str() {
//!         "rename" => { /* ... */ }
//!         "delete" => { /* ... */ }
//!         _ => {}
//!     }
//! }
//! // app.add_observer(on_activate);
//! ```
//!
//! For command-backed or condition-gated menu registries, see `bevy_tempera_input`
//! (feature `widgets`).

use bevy::prelude::*;

mod components;
mod request;
mod systems;
pub(crate) use systems::dress_popup;

pub use bevy_tempera_widgets::menu::{
    HasSubMenu, MENU_WINDOW_MARGIN, MENU_Z_INDEX, MenuAnchor, MenuBehaviorPlugin, MenuClosed,
    MenuItemActivated, MenuItemSpec, MenuLevelOpened, MenuRequest, MenuRootMarker, MenuSystems,
    OpenContextMenu, OpenSubMenu, SubMenuOf, SubmenuTimings, TemperaMenuItem, root_placements,
    submenu_placements,
};
pub use components::{
    DestructiveRow, MenuItemLabel, MenuItemMutedText, MenuPopoverSurface, MenuSeparator,
};
pub use request::MenuItemShortcutExt;

/// The context menu's appearance. Needs `bevy_tempera_widgets::TemperaWidgetsPlugin`
/// (which [`TemperaPlugins`](crate::TemperaPlugins) adds first) for the
/// behaviour, and Bevy's `UiWidgetsPlugins` from the host.
pub struct ContextMenuStylePlugin;

impl Plugin for ContextMenuStylePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<components::DestructiveRow>();
        app.register_type::<components::MenuItemLabel>();
        app.register_type::<components::MenuItemMutedText>();
        app.register_type::<components::MenuPopoverSurface>();
        app.register_type::<components::MenuSeparator>();
        if !app.is_plugin_added::<bevy_tempera_widgets::TemperaWidgetsPlugin>() {
            app.add_plugins(bevy_tempera_widgets::TemperaWidgetsPlugin);
        }

        // `paint_item_highlight` and `MenuStyle` read `MenuTokens`. It has a
        // `Default`, but nothing was calling it — so every system below was
        // scheduled against a resource no code path inserted, and the plugin
        // could not be added to an app without panicking.
        // The tokens are derived from the palette, not constants: three of
        // them were hardcoded white-alpha lifts that read as white-on-white
        // in a light theme. `sync_menu_tokens` owns keeping them current.
        app.init_resource::<crate::menu_tokens::MenuTokens>()
            .register_type::<crate::menu_tokens::MenuTokens>()
            .add_systems(
                Update,
                crate::menu_tokens::sync_menu_tokens.in_set(crate::TemperaSystems::Tokens),
            )
            .add_observer(systems::dress_level)
            .add_systems(
                Update,
                systems::paint_item_highlight.in_set(crate::TemperaSystems::ContextMenu),
            )
            // Outside the chain above: that sequence is the open/hover
            // lifecycle and runs every frame, while this is idle until a
            // theme actually changes. Gated rather than compare-only,
            // because it walks every row's children.
            //
            // `after(sync_menu_tokens)` is load-bearing. The separator's
            // colour comes from `MenuTokens`, which that system derives
            // from the palette on the *same frame* the palette changes.
            // Unordered, this read the stale token, wrote it, and was
            // never revisited — the run condition is false on every later
            // frame, so a one-frame race became a permanently wrong
            // colour. `a_separator_follows_the_theme` fails without this.
            .add_systems(
                Update,
                systems::repaint_menu_surfaces
                    .after(crate::menu_tokens::sync_menu_tokens)
                    .run_if(crate::theme::palette_changed)
                    .in_set(crate::TemperaSystems::Repaint),
            );
    }
}
