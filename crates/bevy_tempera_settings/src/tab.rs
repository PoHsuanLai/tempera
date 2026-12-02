//! What a host declares to add a tab.
//!
//! # Why a registry and not an enum
//!
//! The implementation this replaces had a closed six-variant `SettingsTab`
//! enum, and adding a tab meant editing **four places that had to stay in
//! lockstep**: the enum, a hardcoded `TABS` label table, a `TabBodies`
//! `SystemParam` with six named `Query` fields, and two hand-written
//! six-tuples passed to the visibility system. Miss one and the failure is
//! silent — the six-way `let (Ok(a), Ok(b), …)` destructure meant a single
//! missing body disabled switching for *every* tab.
//!
//! It also could not work at all here. A crate that names `Audio` and
//! `Extensions` is a crate that knows it is running a DAW.
//!
//! So a tab is an entity, and a host declares one by spawning it — the same
//! shape `bevy_tempera_input` uses for commands and `bevy_tempera_dock` for panes.

use bevy::prelude::*;
use bevy_resvg::prelude::SvgAsset;

/// Marker: this entity declares a settings tab.
///
/// Inserting it attaches [`TabLabel`] and [`TabOrder`] at their defaults
/// through Bevy's required-components chain. Override at minimum [`TabId`],
/// which has no useful default — the empty string names nothing.
#[derive(Component, Debug, Clone, Copy, Default, Reflect)]
#[reflect(Component, Default)]
#[require(TabId, TabLabel, TabOrder)]
pub struct SettingsTab;

/// Stable identity for a tab.
///
/// Owned `String` rather than `&'static str`, matching `PaneId` and
/// `PageId`: an extension can mint one at runtime.
///
/// This is also what a session save round-trips, which is why an
/// unrecognised id is *ignorable*: [`SettingsTabs::select`](crate::SettingsTabs::select)
/// does nothing for an id no tab declares.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Reflect)]
#[reflect(Component, Default)]
#[component(immutable)]
pub struct TabId(pub String);

impl TabId {
    /// Borrow the id as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<T: Into<String>> From<T> for TabId {
    fn from(value: T) -> Self {
        Self(value.into())
    }
}

/// The name shown in the sidebar.
#[derive(Component, Debug, Clone, Default, Reflect)]
#[reflect(Component, Default)]
pub struct TabLabel(pub String);

impl<T: Into<String>> From<T> for TabLabel {
    fn from(value: T) -> Self {
        Self(value.into())
    }
}

/// Sidebar sort key; lower goes first. Ties break on [`TabId`].
///
/// A number rather than declaration order, because tabs are declared by
/// whichever crates happen to be present and system order is not a contract
/// a host should have to reason about.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Reflect)]
#[reflect(Component, Default)]
pub struct TabOrder(pub i32);

/// Optional icon for the sidebar entry.
///
/// Outside [`SettingsTab`]'s require chain deliberately: not every tab has
/// one, and there is no useful default `Handle<SvgAsset>` to invent for those
/// that do not.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct TabIcon(pub Handle<SvgAsset>);

/// Marker on the node a tab's content parents into.
///
/// The crate spawns one of these per declared tab and shows exactly the
/// active one. **A host finds its body by [`TabId`] and parents its own
/// content in** — the same inversion `bevy_tempera_dock` uses for panes, and the
/// reason this crate can host a tab whose content lives in a crate it has
/// never heard of.
#[derive(Component, Debug, Clone, Copy, Default, Reflect)]
#[reflect(Component, Default)]
pub struct TabBody;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_gets_its_metadata_peers() {
        let mut world = World::new();
        let tab = world.spawn(SettingsTab).id();

        assert!(world.get::<TabId>(tab).is_some());
        assert!(world.get::<TabLabel>(tab).is_some());
        assert!(world.get::<TabOrder>(tab).is_some());
        assert!(
            world.get::<TabIcon>(tab).is_none(),
            "an icon has no sensible default and must stay opt-in"
        );
    }
}
