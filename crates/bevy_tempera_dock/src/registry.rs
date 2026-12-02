//! Finding a pane by id.
//!
//! Content parents itself into a pane; the dock never pushes content into one.
//! That inversion is deliberate — it is what lets a panel live in a crate the
//! dock has never heard of — and it means the lookup happens often: a panel
//! that spawns once still polls until its pane exists.

use std::collections::HashMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::node::{Pane, PaneId};

/// `PaneId` → `Entity` for the live tree.
///
/// A panel *can* scan `Query<(Entity, &PaneId)>` and compare strings, and that
/// always works. This keeps the poll O(1) instead of O(panes) per panel per
/// frame, and gives the lookup one obvious name.
///
/// Maintained by observers on [`PaneId`]: a pane is indexed when it gains an
/// id and dropped when it loses it or is despawned, so it is correct however a
/// pane came to exist (the dock's build, or a host spawning one itself), and
/// nothing rebuilds it wholesale.
#[derive(Resource, Debug, Clone, Default, Reflect)]
#[reflect(Resource, Default)]
pub struct PaneRegistry {
    by_id: HashMap<String, Entity>,
}

impl PaneRegistry {
    /// The entity for `id`, if that pane is in the current tree.
    pub fn get(&self, id: &str) -> Option<Entity> {
        self.by_id.get(id).copied()
    }

    /// Whether `id` names a pane in the current tree.
    pub fn contains(&self, id: &str) -> bool {
        self.by_id.contains_key(id)
    }

    /// How many panes the tree has.
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// Whether the tree has no panes — true before the first build.
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// Every pane, in unspecified order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Entity)> {
        self.by_id.iter().map(|(id, e)| (id.as_str(), *e))
    }

    pub(crate) fn insert(&mut self, id: &PaneId, entity: Entity) {
        self.by_id.insert(id.0.clone(), entity);
    }

    /// Drop `id`, but only if `entity` is the one registered under it, so a
    /// retired pane cannot evict its replacement.
    pub(crate) fn remove_if_owner(&mut self, id: &PaneId, entity: Entity) {
        if self.by_id.get(&id.0) == Some(&entity) {
            self.by_id.remove(&id.0);
        }
    }
}

/// `On<Insert<PaneId>>`: index the pane. Fires on add and on replacement.
pub(crate) fn register_pane(
    insert: On<Insert<PaneId>>,
    ids: Query<&PaneId>,
    mut registry: ResMut<PaneRegistry>,
) {
    if let Ok(id) = ids.get(insert.entity) {
        registry.insert(id, insert.entity);
    }
}

/// `On<Discard<PaneId>>`: drop the pane. Fires on removal, replacement and
/// despawn, so a replaced id does not stay registered.
pub(crate) fn unregister_pane(
    discard: On<Discard<PaneId>>,
    ids: Query<&PaneId>,
    mut registry: ResMut<PaneRegistry>,
) {
    if let Ok(id) = ids.get(discard.entity) {
        registry.remove_if_owner(id, discard.entity);
    }
}

/// Run condition: true once `id` names a live pane.
///
/// Lets a panel write `.run_if(pane_exists("browser"))` instead of opening
/// every system with the same early-return. The same idiom `bevy_tempera_input`
/// uses for command conditions.
///
/// ```
/// use bevy::prelude::*;
/// use bevy_tempera_dock::pane_exists;
///
/// # fn spawn_my_panel() {}
/// let mut app = App::new();
/// app.add_systems(Update, spawn_my_panel.run_if(pane_exists("browser")));
/// ```
pub fn pane_exists(id: &'static str) -> impl Fn(Option<Res<PaneRegistry>>) -> bool + Clone {
    move |registry| registry.is_some_and(|r| r.contains(id))
}

/// Convenience access to panes for content that parents itself in.
#[derive(SystemParam)]
pub struct Panes<'w, 's> {
    registry: Option<Res<'w, PaneRegistry>>,
    /// Fallback scan, so a `Panes` still resolves in a world where the
    /// registry resource was never inserted (a bare test world, say).
    panes: Query<'w, 's, (Entity, &'static PaneId), With<Pane>>,
}

impl Panes<'_, '_> {
    /// The entity for `id`, if that pane exists.
    pub fn get(&self, id: &str) -> Option<Entity> {
        if let Some(registry) = &self.registry
            && let Some(entity) = registry.get(id)
        {
            return Some(entity);
        }
        self.panes
            .iter()
            .find(|(_, pane_id)| pane_id.as_str() == id)
            .map(|(entity, _)| entity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registered_pane_is_found_by_id() {
        let mut registry = PaneRegistry::default();
        let entity = Entity::from_raw_u32(7).unwrap();
        registry.insert(&PaneId::from("browser"), entity);

        assert_eq!(registry.get("browser"), Some(entity));
        assert!(registry.contains("browser"));
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn an_unknown_id_is_absent_rather_than_an_error() {
        // Content polls until its pane appears, so "not yet" and "never" have
        // to be the same answer at this level.
        let registry = PaneRegistry::default();
        assert_eq!(registry.get("nope"), None);
        assert!(registry.is_empty());
    }

    #[test]
    fn a_retired_pane_does_not_evict_its_replacement() {
        let mut registry = PaneRegistry::default();
        let old = Entity::from_raw_u32(1).unwrap();
        let new = Entity::from_raw_u32(2).unwrap();
        registry.insert(&PaneId::from("a"), new);
        registry.remove_if_owner(&PaneId::from("a"), old);
        assert_eq!(registry.get("a"), Some(new));
        registry.remove_if_owner(&PaneId::from("a"), new);
        assert!(registry.is_empty());
    }

    #[test]
    fn the_observers_follow_a_pane_id_through_its_life() {
        let mut world = World::new();
        world.init_resource::<PaneRegistry>();
        world.add_observer(register_pane);
        world.add_observer(unregister_pane);

        let pane = world.spawn((Pane, PaneId::from("a"))).id();
        assert_eq!(world.resource::<PaneRegistry>().get("a"), Some(pane));

        world.entity_mut(pane).despawn();
        assert!(world.resource::<PaneRegistry>().is_empty());
    }

    #[test]
    fn replacing_a_pane_id_moves_the_entry() {
        let mut world = World::new();
        world.init_resource::<PaneRegistry>();
        world.add_observer(register_pane);
        world.add_observer(unregister_pane);

        let pane = world.spawn((Pane, PaneId::from("a"))).id();
        world.entity_mut(pane).insert(PaneId::from("b"));

        let registry = world.resource::<PaneRegistry>();
        assert_eq!(registry.get("b"), Some(pane));
        assert_eq!(registry.get("a"), None, "the old id stayed registered");
    }

    #[test]
    fn re_inserting_an_id_repoints_it() {
        // A rebuild spawns fresh entities for the same ids; the registry must
        // end up pointing at the new tree, not the retired one.
        let mut registry = PaneRegistry::default();
        let old = Entity::from_raw_u32(1).unwrap();
        let new = Entity::from_raw_u32(2).unwrap();
        registry.insert(&PaneId::from("a"), old);
        registry.insert(&PaneId::from("a"), new);
        assert_eq!(registry.get("a"), Some(new));
        assert_eq!(registry.len(), 1);
    }
}
