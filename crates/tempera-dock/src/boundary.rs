//! Where the seams are, for chrome that wants to sit on one.
//!
//! A toggle that shows and hides a panel reads best when it sits *on* the edge
//! it controls rather than beside it. Doing that needs a number — where the
//! edge is, right now, in logical pixels — and the question is who owns it.
//!
//! # Declare and resolve, not measure and cache
//!
//! The obvious implementation is for the chrome to name a pane and read its
//! `ComputedNode`. That works and has two costs. The reader ends up naming a
//! specific pane, so a bar wanting to track a *different* panel is a code
//! change; and only things with a `ComputedNode` can be tracked at all, which
//! excludes the overlays this crate deliberately does not model as panes.
//!
//! So the direction is inverted. **Whoever owns an edge declares where it is;
//! whoever wants to sit on one reads by id.** [`declare_pane_boundaries`] does
//! that for panes, by putting a [`PaneBoundary`] component on each pane. An
//! overlay declares its own edge by spawning an entity with a [`PaneId`] and a
//! [`PaneBoundary`]; readers go through the [`Boundaries`] parameter.
//!
//! That is the same inversion [`PaneRegistry`](crate::PaneRegistry) makes for
//! entities, and it buys the same thing: a reader that does not know what it
//! is reading about.
//!
//! # Absence is the vanishing case, and it is the writer's to signal
//!
//! A hidden pane measures zero. A closed overlay has no edge at all. Chrome
//! anchored to either must not jump to `x = 0` — that is off-window, and
//! exactly when a user wants to click it to bring the thing back.
//!
//! The rule is one line in each direction: a **writer removes its
//! [`PaneBoundary`]** when its edge does not exist, and a **reader keeps its
//! last position** when it is missing. Neither consults a visibility flag, and the policy is
//! stated once rather than re-derived at each reader.
//!
//! This is why [`declare_pane_boundaries`] removes on a zero measurement
//! rather than writing the zero: a stored zero is a lie that every reader then
//! has to special-case.
//!
//! # It is not a cache
//!
//! A second place a position lives is only safe if it cannot go stale. This
//! one is recomputed every frame from the live layout (and written only when
//! it changed, so `Changed<PaneBoundary>` means the edge moved) and removed the
//! frame its subject stops being laid out, so there is no state to invalidate — the
//! failure mode a cache has (a *removal* nobody notices) is the one case
//! handled explicitly.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};

use crate::node::{Pane, PaneId};

/// Where this node's trailing edge is, in logical pixels from the window's
/// left.
///
/// On every laid-out [`Pane`], maintained by [`declare_pane_boundaries`].
/// Anything else (a floating panel, a rail, a HUD) declares its own by
/// spawning a [`PaneId`] together with a `PaneBoundary` and updating it.
///
/// **Absent means "no such edge right now"**: see the module docs.
/// `Changed<PaneBoundary>` fires only when the edge moved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Component)]
pub struct PaneBoundary(pub f32);

/// Read edges by id.
///
/// ```ignore
/// fn anchor(boundaries: Boundaries, mut node: Single<&mut Node, With<MyToggle>>) {
///     // Absent means "no such edge right now" - hold the last position.
///     let Some(x) = boundaries.get("browser") else { return };
///     node.left = Val::Px(x - TOGGLE_WIDTH / 2.0);
/// }
/// ```
#[derive(SystemParam)]
pub struct Boundaries<'w, 's> {
    edges: Query<'w, 's, (&'static PaneId, &'static PaneBoundary)>,
}

impl Boundaries<'_, '_> {
    /// Where `id`'s edge is, or `None` if it has none right now.
    ///
    /// `None` is the *normal* state for a hidden pane or a closed overlay, not
    /// an error. See the module docs for what a reader should do with it.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<f32> {
        self.edges
            .iter()
            .find(|(pane, _)| pane.as_str() == id)
            .map(|(_, edge)| edge.0)
    }

    /// Every declared edge.
    pub fn iter(&self) -> impl Iterator<Item = (&str, f32)> {
        self.edges.iter().map(|(id, edge)| (id.as_str(), edge.0))
    }

    /// Whether anything is declared.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }
}

/// Declare every pane's trailing edge as a [`PaneBoundary`].
///
/// The *trailing* edge — right in a row, bottom in a column — because that is
/// the seam a pane shares with what follows it, and the one a divider sits on.
/// A leading edge is the previous sibling's trailing edge, so declaring both
/// would be two names for one number.
///
/// A pane measuring zero is hidden or not yet laid out; its component is
/// **removed** rather than set to zero. See the module docs. An unchanged edge
/// is not rewritten.
pub fn declare_pane_boundaries(
    mut commands: Commands,
    mut panes: Query<
        (
            Entity,
            &ComputedNode,
            &UiGlobalTransform,
            Option<&mut PaneBoundary>,
        ),
        With<Pane>,
    >,
) {
    for (entity, computed, transform, boundary) in &mut panes {
        let size = computed.size() * computed.inverse_scale_factor;
        if size.x <= 0.0 || size.y <= 0.0 {
            // Hidden, or not laid out yet. Withdraw rather than declare a zero
            // that every reader would have to special-case.
            if boundary.is_some() {
                commands.entity(entity).remove::<PaneBoundary>();
            }
            continue;
        }
        // `UiGlobalTransform` is the node's *centre*, so the trailing edge is
        // half a width further on.
        let right =
            PaneBoundary(transform.translation.x * computed.inverse_scale_factor + size.x / 2.0);
        match boundary {
            Some(mut current) => {
                current.set_if_neq(right);
            }
            None => {
                commands.entity(entity).insert(right);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    fn laid_out(world: &mut World, id: &str, width: f32, centre_x: f32) -> Entity {
        let entity = world
            .spawn((Pane, PaneId::from(id), ComputedNode::default()))
            .id();
        let mut computed = world.get_mut::<ComputedNode>(entity).unwrap();
        computed.size = Vec2::new(width, 100.0);
        computed.inverse_scale_factor = 1.0;
        world
            .entity_mut(entity)
            .insert(UiGlobalTransform::from_translation(Vec2::new(
                centre_x, 50.0,
            )));
        entity
    }

    fn read(world: &mut World, id: &'static str) -> Option<f32> {
        world
            .run_system_once(move |b: Boundaries| b.get(id))
            .unwrap()
    }

    #[test]
    fn an_absent_edge_reads_as_none_rather_than_zero() {
        // The distinction the whole design rests on: zero is a *position*, and
        // a reader that received it would put its chrome at the window's left
        // edge. `None` says "there is no edge", which is a different claim.
        let mut world = World::new();
        assert_eq!(read(&mut world, "browser"), None);

        let pane = laid_out(&mut world, "browser", 200.0, 100.0);
        world.run_system_once(declare_pane_boundaries).unwrap();
        assert_eq!(read(&mut world, "browser"), Some(200.0));

        // The pane is hidden: it measures zero and its edge is withdrawn.
        world.get_mut::<ComputedNode>(pane).unwrap().size = Vec2::ZERO;
        world.run_system_once(declare_pane_boundaries).unwrap();
        assert_eq!(
            read(&mut world, "browser"),
            None,
            "a withdrawn edge must not linger; chrome would sit on a seam that \
             is not there"
        );
    }

    #[test]
    fn an_unchanged_edge_is_not_rewritten() {
        let mut world = World::new();
        let pane = laid_out(&mut world, "a", 200.0, 100.0);
        world.run_system_once(declare_pane_boundaries).unwrap();
        world.clear_trackers();

        world.run_system_once(declare_pane_boundaries).unwrap();
        let changed = world.entity(pane).get_ref::<PaneBoundary>().unwrap();
        assert!(!changed.is_changed(), "same edge, no change flag");

        world.get_mut::<ComputedNode>(pane).unwrap().size.x = 300.0;
        world.run_system_once(declare_pane_boundaries).unwrap();
        let changed = world.entity(pane).get_ref::<PaneBoundary>().unwrap();
        assert!(changed.is_changed(), "a moved edge is flagged");
        assert_eq!(changed.0, 250.0);
    }

    #[test]
    fn an_overlay_declares_its_own_edge_by_id() {
        let mut world = World::new();
        world.spawn((PaneId::from("palette"), PaneBoundary(420.0)));
        assert_eq!(read(&mut world, "palette"), Some(420.0));
    }
}
