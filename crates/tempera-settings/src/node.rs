//! The live dialog, as components.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::auto_directional_navigation::AutoDirectionalNavigation;
use bevy::ui_widgets::{Tab, TabList};

use crate::tab::TabId;

/// Marker on the settings dialog root — the entity tempera's
/// `spawn_dialog` hands back. Which tab is showing is the
/// [`SelectedTab`](bevy::ui_widgets::SelectedTab) on its [`SettingsSidebar`].
#[derive(Component, Debug, Clone, Copy, Default, Reflect)]
#[reflect(Component, Default)]
pub struct SettingsDialog;

/// The row holding the sidebar and the body.
#[derive(Component, Debug, Clone, Copy, Default, Reflect)]
#[reflect(Component, Default)]
pub struct SettingsContentRow;

/// The sidebar column of tab entries: a vertical Bevy
/// [`TabList`](bevy::ui_widgets::TabList) whose [`SelectedTab`](bevy::ui_widgets::SelectedTab)
/// is the dialog's selection.
///
/// Bevy owns the behaviour: click, Enter/Space, Up/Down/Home/End, roving
/// `TabIndex`, `Selected` markers and the accessibility roles. A user action
/// emits `ValueChange<Option<Entity>>` from this entity; see
/// [`SettingsSelfUpdate`] for who applies it.
#[derive(Component, Debug, Clone, Copy, Default, Reflect)]
#[reflect(Component, Default)]
#[require(TabList)]
pub struct SettingsSidebar;

/// One sidebar entry, naming the tab it selects. A Bevy [`Tab`] (a direct child
/// of the [`SettingsSidebar`]), focusable, hoverable and a directional-navigation
/// participant, so a host that binds arrows or a gamepad reaches the content
/// beside the sidebar.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
#[component(immutable)]
#[require(Tab, Hovered, AutoDirectionalNavigation)]
pub struct SidebarEntry(pub TabId);

/// Whether the settings plugin applies a sidebar selection itself.
///
/// `true` (the default) attaches Bevy's `tablist_self_update` to the sidebar
/// **entity only**: a click or key on a sidebar entry selects it, with no host
/// code, and no other `TabList` in the app is touched (the global
/// `tablist_self_update` would stamp every one). A settings dialog is an
/// app-shell composition that should work out of the box, which is why this
/// differs from the widgets, whose self-update is the app's to add.
///
/// Set `false` before the dialog is built to take over: the sidebar then only
/// *proposes* (`ValueChange<Option<Entity>>` from the sidebar) and the host
/// decides, for example to ask about unsaved changes first. The opt-out holds
/// even when the host adds `TemperaSelfUpdatePlugin`: the sidebar then carries
/// `SelfUpdateOptOut`, which tempera's `tablist_self_update` honours.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Resource, Default)]
pub struct SettingsSelfUpdate(pub bool);

impl Default for SettingsSelfUpdate {
    fn default() -> Self {
        Self(true)
    }
}

/// The scrollable column that tab bodies live in.
#[derive(Component, Debug, Clone, Copy, Default, Reflect)]
#[reflect(Component, Default)]
pub struct SettingsBody;

/// Whether the dialog is showing.
///
/// A component on the dialog root rather than a resource, so a host with
/// two dialogs can open them independently — and so "is it open" is read
/// off the same entity that carries which tab is active.
///
/// This crate never sets it. Opening is a host decision (a menu item, a
/// keybind, a command), and closing is reported by tempera's
/// `DialogDismissed`, which the host maps back. See the crate docs on why
/// the flag is not swallowed here.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Reflect)]
#[reflect(Component, Default)]
pub struct SettingsOpen(pub bool);
