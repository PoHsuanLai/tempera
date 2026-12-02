//! Right-click context menu — bevy_ui-based.
//!
//! Built on top of [`bevy::ui_widgets::menu`] (headless behavior:
//! focus, keyboard nav, click activation, focus-loss dismissal) and
//! [`bevy::ui_widgets::popover`] (declarative positioning for
//! submenus). Tempera adds:
//!
//! 1. **Open-at-screen-position** — Bevy's `MenuPopup` is normally
//!    opened by a `MenuButton` and anchored to it. For right-click
//!    menus we instead spawn the popup with absolute positioning
//!    computed from the cursor.
//! 2. **String-id activation** — Bevy fires an [`Activate { entity }`]
//!    trigger; we translate that into a [`MenuItemActivated { id }`]
//!    message keyed by the string the caller supplied via
//!    [`MenuItemSpec::new`].
//! 3. **Styled spawn helpers** — a `MenuRequest` of `MenuItemSpec`
//!    becomes a styled entity tree using the [`crate::theme::Theme`]
//!    resource.
//!
//! # Opening a menu
//!
//! ```ignore
//! use tempera::context_menu::{MenuItemSpec, OpenContextMenu, MenuRequest};
//!
//! fn on_right_click(mut writer: MessageWriter<OpenContextMenu>) {
//!     writer.write(OpenContextMenu(MenuRequest {
//!         anchor: Vec2::new(120.0, 80.0),
//!         items: vec![
//!             MenuItemSpec::new("rename").label("Rename"),
//!             MenuItemSpec::new("delete").label("Delete").destructive(),
//!         ],
//!     }));
//! }
//! ```
//!
//! # Receiving a click
//!
//! ```ignore
//! fn on_activate(mut reader: MessageReader<MenuItemActivated>) {
//!     for ev in reader.read() {
//!         match ev.id.as_str() {
//!             "rename" => { /* ... */ }
//!             "delete" => { /* ... */ }
//!             _ => {}
//!         }
//!     }
//! }
//! ```
//!
//! # Building a menu
//!
//! Build a `Vec<MenuItemSpec>` and send [`OpenContextMenu`] with a
//! screen-space anchor. For command-backed or condition-gated menu
//! registries, see `tempera-input` (feature `widgets`).

use bevy::input_focus::tab_navigation::TabNavigationPlugin;
use bevy::input_focus::{InputDispatchPlugin, InputFocusPlugin};
use bevy::prelude::*;
use bevy::ui_widgets::MenuPlugin;
use bevy::ui_widgets::popover::PopoverPlugin;

use crate::theme::ThemePlugin;

mod components;
mod request;
mod systems;

pub use components::{
    DestructiveRow, HasSubMenu, MenuItemLabel, MenuItemMutedText, MenuPopoverSurface,
    MenuRootMarker, MenuSeparator, SubMenuChild, SubMenuOf, TemperaMenuItem,
};
pub use request::{MenuItemSpec, MenuRequest};

/// Message: open a context menu at a window-space position. Any
/// existing tempera menu is despawned first.
#[derive(Message, Debug, Clone)]
pub struct OpenContextMenu(pub MenuRequest);

/// Message: the user clicked or keyboard-activated an item.
///
/// Carries both the string `id` supplied via [`MenuItemSpec::new`]
/// and the caller-side definition `entity` from
/// [`MenuItemSpec::origin`] (when set). Routers can match on
/// whichever is more convenient; `entity` is preferred when the
/// caller wants to attach activation behavior as components.
#[derive(Message, Debug, Clone)]
pub struct MenuItemActivated {
    pub id: String,
    pub entity: Option<Entity>,
}

/// Message: a context menu closed, for any reason.
///
/// Dismissal happens through several paths — Escape, activation, a click
/// outside, focus loss — and a host that stashed state for the menu
/// needs one place to clear it.
#[derive(Message, Debug, Clone, Copy)]
pub struct MenuClosed;

pub struct ContextMenuPlugin;

impl Plugin for ContextMenuPlugin {
    fn build(&self, app: &mut App) {
        // Idempotent — `is_plugin_added` keeps these registrations
        // safe if the consumer has already added the plugins (e.g.
        // because they use other bevy_ui_widgets widgets or
        // `TemperaPlugins`).
        if !app.is_plugin_added::<ThemePlugin>() {
            app.add_plugins(ThemePlugin);
        }
        if !app.is_plugin_added::<InputDispatchPlugin>() {
            app.add_plugins(InputDispatchPlugin);
        }
        // `InputDispatchPlugin` adds `dispatch_focused_input`, which reads an
        // `InputFocus` resource it does not insert — `InputFocusPlugin` owns
        // that. Adding the dispatcher alone leaves systems scheduled against a
        // missing resource, and a missing resource fails system-parameter
        // validation outright rather than reading empty, so the app panics on
        // its first frame.
        if !app.is_plugin_added::<InputFocusPlugin>() {
            app.add_plugins(InputFocusPlugin);
        }
        if !app.is_plugin_added::<TabNavigationPlugin>() {
            app.add_plugins(TabNavigationPlugin);
        }
        if !app.is_plugin_added::<MenuPlugin>() {
            app.add_plugins(MenuPlugin);
        }
        if !app.is_plugin_added::<PopoverPlugin>() {
            app.add_plugins(PopoverPlugin);
        }

        systems::observe_submenu_hover(app);

        // `paint_item_highlight` and `MenuStyle` read `MenuTokens`. It has a
        // `Default`, but nothing was calling it — so every system below was
        // scheduled against a resource no code path inserted, and the plugin
        // could not be added to an app without panicking.
        // The tokens are derived from the palette, not constants: three of
        // them were hardcoded white-alpha lifts that read as white-on-white
        // in a light theme. `sync_menu_tokens` owns keeping them current.
        app.init_resource::<crate::menu_tokens::MenuTokens>()
            .add_systems(
                Update,
                crate::menu_tokens::sync_menu_tokens.in_set(crate::TemperaSystems::Tokens),
            )
            .add_message::<OpenContextMenu>()
            .add_message::<MenuItemActivated>()
            .add_message::<MenuClosed>()
            .add_observer(systems::on_activate)
            .add_observer(systems::on_close_all)
            .add_observer(systems::report_menu_closed)
            .add_systems(
                Update,
                (
                    systems::open_requested_menus,
                    systems::tick_submenu_close_timers,
                    systems::manage_submenus,
                    systems::paint_item_highlight,
                    systems::dismiss_on_outside_right_click,
                )
                    .chain()
                    .in_set(crate::TemperaSystems::ContextMenu),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_a_menu_is_reported_however_it_closed() {
        let mut app = App::new();
        app.add_message::<MenuClosed>()
            .add_observer(systems::report_menu_closed);

        let root = app
            .world_mut()
            .spawn(MenuRootMarker { opened_at_frame: 0 })
            .id();
        app.update();
        assert_eq!(app.world().resource::<Messages<MenuClosed>>().len(), 0);

        app.world_mut().entity_mut(root).despawn();
        assert_eq!(
            app.world().resource::<Messages<MenuClosed>>().len(),
            1,
            "despawning the root reports a close"
        );
    }
}
