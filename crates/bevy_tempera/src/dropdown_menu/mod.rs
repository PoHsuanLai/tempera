//! Dropdown menu — a button that opens a menu popup placed against itself.
//!
//! The behaviour is `bevy_tempera_widgets::dropdown`, built on Bevy's `MenuButton`
//! and `MenuPopup` the way `bevy_feathers` builds a menu: the popup is a
//! `Popover` child of the dropdown root, placed below the trigger (above it at
//! the render target's edge), on the trigger's own render target, and not
//! clipped by an ancestor. Bevy supplies arrow-key navigation, Enter/Space
//! activation, Escape and focus-loss dismissal. It does not go through
//! `OpenContextMenu`; that stays for cursor-anchored context menus.
//!
//! The rows are the shared menu rows: the same [`MenuItemSpec`](bevy_tempera_widgets::menu::MenuItemSpec), the same look
//! (this module reuses the context menu's surface), the same
//! [`MenuItemActivated`](crate::context_menu::MenuItemActivated) message. A
//! dropdown is an *action* menu with nothing selected; a select, which is a
//! value picker, is [`crate::select`].
//!
//! ## Spawning
//!
//! ```ignore
//! use bevy_tempera::dropdown_menu::{spawn_dropdown, DropdownItems};
//!
//! let items = vec![
//!     MenuItemSpec::new("save").label("Save").shortcut("⌘S"),
//!     MenuItemSpec::new("save_as").label("Save As…"),
//! ];
//! let id = spawn_dropdown(&mut commands, &style, "File", items);
//! ```
//!
//! Receive activations through the same channel as context menus:
//!
//! ```ignore
//! app.add_observer(|ev: On<MenuItemActivated>| { /* match ev.id */ });
//! ```

use bevy::prelude::*;

use crate::context_menu::ContextMenuStylePlugin;

mod spawn;

pub use bevy_tempera_widgets::dropdown::{
    Dropdown, DropdownButton, DropdownItems, DropdownPopup, DropdownPopupOpened,
    dropdown_placements,
};
pub use spawn::{DropdownStyle, spawn_dropdown};

/// Adds the dropdown menu styling systems.
pub struct DropdownMenuStylePlugin;

impl Plugin for DropdownMenuStylePlugin {
    fn build(&self, app: &mut App) {
        // The menu surface, rows, tokens and their repaint are the context
        // menu's; `ContextMenuStylePlugin` adds the behaviour plugins too.
        if !app.is_plugin_added::<ContextMenuStylePlugin>() {
            app.add_plugins(ContextMenuStylePlugin);
        }
        app.add_observer(dress_popup);
    }
}

fn dress_popup(
    on: On<DropdownPopupOpened>,
    mut commands: Commands,
    style: crate::menu_tokens::MenuStyle,
) {
    crate::context_menu::dress_popup(&mut commands, on.popup, &on.items, &style);
}
