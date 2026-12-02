//! Finding a tab body by id.
//!
//! Content parents itself into a tab body; this crate never pushes content
//! into one. That inversion is what lets a tab's content live in a crate
//! this one has never heard of — the same contract `bevy_tempera_dock` gives a
//! pane, and the reason an unrecognised id is *ignorable* rather than
//! wrong.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use bevy::ui_widgets::SelectedTab;

use crate::node::{SettingsSidebar, SidebarEntry};
use crate::tab::{TabBody, TabId};

/// Convenience access to tab bodies for content that parents itself in.
///
/// ```ignore
/// fn spawn_audio_tab(mut commands: Commands, bodies: TabBodies, mine: Query<(), With<MyTab>>) {
///     if !mine.is_empty() { return; }              // spawn once
///     let Some(body) = bodies.get("audio") else { return };  // poll until it exists
///     commands.spawn((MyTab, ChildOf(body)));
/// }
/// ```
#[derive(SystemParam)]
pub struct TabBodies<'w, 's> {
    bodies: Query<'w, 's, (Entity, &'static TabId), With<TabBody>>,
}

impl TabBodies<'_, '_> {
    /// The body entity for `id`, if that tab exists yet.
    ///
    /// `None` covers both "not built yet" and "no such tab", deliberately:
    /// a panel polls until its body appears, so the two must be the same
    /// answer at this level.
    pub fn get(&self, id: &str) -> Option<Entity> {
        self.bodies
            .iter()
            .find(|(_, body_id)| body_id.as_str() == id)
            .map(|(entity, _)| entity)
    }

    /// Whether `id` names a live tab body.
    pub fn contains(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    /// Every tab body, in unspecified order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Entity)> {
        self.bodies.iter().map(|(e, id)| (id.as_str(), e))
    }
}

/// Run condition: true once `id` names a live tab body.
///
/// Lets a panel write `.run_if(tab_exists("audio"))` instead of opening
/// every system with the same early return.
pub fn tab_exists(id: &'static str) -> impl Fn(Query<&TabId, With<TabBody>>) -> bool + Clone {
    move |bodies| bodies.iter().any(|body_id| body_id.as_str() == id)
}

/// Reading and choosing a dialog's selected tab by id.
///
/// The selection itself is Bevy's [`SelectedTab`] on the dialog's
/// [`SettingsSidebar`]; this maps it to and from [`TabId`]s, which is what a
/// session save round-trips.
///
/// ```ignore
/// fn restore(mut commands: Commands, tabs: SettingsTabs, dialog: Single<Entity, With<SettingsDialog>>) {
///     tabs.select(&mut commands, *dialog, "audio"); // an unknown id is ignored
/// }
/// ```
#[derive(SystemParam)]
pub struct SettingsTabs<'w, 's> {
    children: Query<'w, 's, &'static Children>,
    sidebars: Query<'w, 's, &'static SelectedTab, With<SettingsSidebar>>,
    entries: Query<'w, 's, (Entity, &'static SidebarEntry)>,
}

impl SettingsTabs<'_, '_> {
    fn sidebar_of(&self, dialog: Entity) -> Option<Entity> {
        self.children
            .iter_descendants(dialog)
            .find(|e| self.sidebars.contains(*e))
    }

    /// The id of the tab `dialog` is showing, if one is selected.
    pub fn selected(&self, dialog: Entity) -> Option<&TabId> {
        let selected = self.sidebars.get(self.sidebar_of(dialog)?).ok()?.0?;
        self.entries.get(selected).ok().map(|(_, entry)| &entry.0)
    }

    /// Whether `id` is the tab `dialog` is showing.
    pub fn is_selected(&self, dialog: Entity, id: &str) -> bool {
        self.selected(dialog).is_some_and(|s| s.as_str() == id)
    }

    /// Select the tab `id` in `dialog`. Returns whether such a tab exists.
    ///
    /// An id nothing claims is ignorable, not an error: a saved session naming
    /// a tab this build no longer ships must not break the dialog (the same
    /// doctrine as an unknown `PaneId` or saved keybind).
    ///
    /// This writes `SelectedTab` directly, as the host's own decision; it does
    /// not go through the sidebar's proposal event.
    pub fn select(&self, commands: &mut Commands, dialog: Entity, id: &str) -> bool {
        let Some(sidebar) = self.sidebar_of(dialog) else {
            return false;
        };
        let Some(entry) = self.children.get(sidebar).ok().and_then(|kids| {
            kids.iter().find(|kid| {
                self.entries
                    .get(*kid)
                    .is_ok_and(|(_, entry)| entry.0.as_str() == id)
            })
        }) else {
            return false;
        };
        commands.entity(sidebar).insert(SelectedTab(Some(entry)));
        true
    }
}
