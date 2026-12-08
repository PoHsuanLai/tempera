//! When a command applies, and who wins when several do.
//!
//! Two commands may share a chord. `Escape` in a code editor means close the
//! completion popup, else collapse the multi-cursor, else close the find bar,
//! else leave the terminal — four handlers, one key, all reachable from the
//! same focused widget. What separates them is *application state*, not focus,
//! which is why tempera discriminates with conditions rather than with a focus
//! hierarchy.
//!
//! A condition is an ordinary Bevy run condition: any read-only system
//! returning `bool`. That buys `.and_then()`, `.or_else()` and `not()` for free, plus
//! `Res<T>` and `Query` injection, and means the application writes plain
//! typed systems instead of strings in a bespoke expression language:
//!
//! ```
//! use bevy::prelude::*;
//! use bevy_tempera_input::condition::{When, passes};
//!
//! #[derive(Resource, Default)]
//! struct Transport { playing: bool }
//! #[derive(Resource, Default)]
//! struct Selection(Vec<Entity>);
//!
//! fn is_playing(t: Res<Transport>) -> bool { t.playing }
//! fn has_selection(s: Res<Selection>) -> bool { !s.0.is_empty() }
//!
//! let mut world = World::new();
//! world.init_resource::<Transport>();
//! world.init_resource::<Selection>();
//!
//! let gated = world
//!     .spawn(When::new(is_playing.and_then(not(has_selection))))
//!     .id();
//! assert!(!passes(&mut world, gated));
//!
//! world.resource_mut::<Transport>().playing = true;
//! assert!(passes(&mut world, gated), "playing, nothing selected");
//! ```
//!
//! # Evaluating outside the scheduler
//!
//! Conditions normally run as part of `run_if`. Dispatch needs them on demand,
//! so a [`When`] is registered as a one-shot system (`World::register_system`)
//! the first time it is evaluated, and run with `World::run_system`. Bevy owns
//! the system's parameter state, change ticks and `Local`s, so a condition that
//! uses `Changed<T>` sees the window between its own runs, and no `Box<dyn
//! System>` is moved on and off the entity. The one-shot is unregistered when
//! the `When` is removed, replaced or its entity despawned.

use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::schedule::{BoxedCondition, SystemCondition};
use bevy::ecs::system::SystemId;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;

/// Gate on application state: this applies only when the condition holds.
///
/// An entity with no `When` is unconditional.
///
/// # Not only for commands
///
/// A command fires when its chord is pressed *and* its `When` passes. A
/// context-menu row is collected when its `When` passes. An inspector section
/// shows when its `When` passes. Same question — "does this apply right now?"
/// — so it is one type, sitting on whatever entity is asking.
///
/// `context_menu::VisibleWhen` was an independent second implementation of
/// exactly this, down to the field names and the errors-are-false rule. It is
/// now an alias.
#[derive(Component, Reflect)]
#[component(on_discard = unregister_condition)]
#[reflect(Component)]
pub struct When {
    /// The condition until it is registered. `When::new` has no `World`, so
    /// registration happens at the first evaluation.
    #[reflect(ignore)]
    pending: Option<BoxedCondition>,
    /// The registered one-shot system.
    #[reflect(ignore)]
    system: Option<SystemId<(), bool>>,
}

impl When {
    /// Wrap a Bevy run condition.
    pub fn new<M>(condition: impl SystemCondition<M>) -> Self {
        Self {
            pending: Some(Box::new(IntoSystem::into_system(condition))),
            system: None,
        }
    }
}

/// Free the one-shot system when its `When` goes away.
///
/// `on_discard` rather than `on_remove`: it also fires when a new `When` is
/// inserted over the old one, which would otherwise leak the old system.
fn unregister_condition(mut world: DeferredWorld, ctx: HookContext) {
    let Some(id) = world.get::<When>(ctx.entity).and_then(|w| w.system) else {
        return;
    };
    world.commands().queue(move |world: &mut World| {
        let _ = world.unregister_system(id);
    });
}

/// Register `entity`'s condition if it has not been yet, and return its id.
fn condition_id(world: &mut World, entity: Entity) -> Option<SystemId<(), bool>> {
    let mut when = world.get_mut::<When>(entity)?;
    let when = when.bypass_change_detection();
    if let Some(id) = when.system {
        return Some(id);
    }
    let pending = when.pending.take()?;
    let id = world.register_boxed_system(pending);
    world
        .get_mut::<When>(entity)?
        .bypass_change_detection()
        .system = Some(id);
    Some(id)
}

/// Evaluate the `When` on `entity`, if it has one. No gate means `true`.
///
/// Registers the condition on first use, so a gate added at runtime works
/// without its owner priming it. A condition that cannot run (a missing
/// resource, say) is `false`: an unevaluatable gate must not silently behave
/// as "allow".
pub fn passes(world: &mut World, entity: Entity) -> bool {
    if !world.entity(entity).contains::<When>() {
        return true;
    }
    let Some(id) = condition_id(world, entity) else {
        error!("[bevy_tempera_input] condition has nothing to run; treating as false");
        return false;
    };
    match world.run_system(id) {
        Ok(passed) => passed,
        Err(e) => {
            error!("[bevy_tempera_input] condition failed to run: {e}; treating as false");
            false
        }
    }
}

/// Tie-break among commands whose conditions all pass. Higher wins.
///
/// Absent means zero. Most commands never need this — it matters only where
/// several genuinely-applicable handlers share a chord, and the order between
/// them is a real product decision rather than an accident of registration.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default, Reflect)]
#[reflect(Component, Default)]
pub struct Priority(pub i32);

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Resource, Default)]
    struct Playing(bool);

    fn is_playing(p: Res<Playing>) -> bool {
        p.0
    }

    fn gate(world: &mut World, when: When) -> Entity {
        world.spawn(when).id()
    }

    #[test]
    fn evaluates_against_live_world_state() {
        let mut world = World::new();
        world.init_resource::<Playing>();
        let e = gate(&mut world, When::new(is_playing));

        assert!(!passes(&mut world, e), "starts false");
        world.resource_mut::<Playing>().0 = true;
        assert!(passes(&mut world, e), "follows the resource");
    }

    #[test]
    fn composes_with_the_standard_combinators() {
        let mut world = World::new();
        world.init_resource::<Playing>();
        let e = gate(&mut world, When::new(not(is_playing)));

        assert!(passes(&mut world, e));
        world.resource_mut::<Playing>().0 = true;
        assert!(!passes(&mut world, e));
    }

    #[test]
    fn a_condition_that_cannot_run_denies_rather_than_allows() {
        // `Playing` was never inserted, so the system's parameter fails.
        let mut world = World::new();
        let e = gate(&mut world, When::new(is_playing));
        assert!(
            !passes(&mut world, e),
            "a gate that cannot be evaluated must not open"
        );
    }

    #[test]
    fn the_one_shot_system_is_registered_once_and_freed_with_the_gate() {
        let mut world = World::new();
        world.init_resource::<Playing>();
        let count = |w: &mut World| {
            w.query::<&bevy::ecs::system::SystemIdMarker>()
                .iter(w)
                .count()
        };

        let e = gate(&mut world, When::new(is_playing));
        assert!(!passes(&mut world, e));
        assert!(!passes(&mut world, e));
        assert_eq!(count(&mut world), 1, "evaluating twice registers once");

        world.entity_mut(e).despawn();
        assert_eq!(count(&mut world), 0, "the system goes with its gate");
    }

    #[test]
    fn replacing_a_gate_frees_the_old_system() {
        let mut world = World::new();
        world.init_resource::<Playing>();
        let e = gate(&mut world, When::new(is_playing));
        assert!(!passes(&mut world, e));

        world.entity_mut(e).insert(When::new(not(is_playing)));
        assert!(
            passes(&mut world, e),
            "the new condition is the one that runs"
        );
        let n = world
            .query::<&bevy::ecs::system::SystemIdMarker>()
            .iter(&world)
            .count();
        assert_eq!(n, 1);
    }

    #[test]
    fn priority_orders_and_defaults_to_zero() {
        assert!(Priority(30) > Priority(10));
        assert_eq!(Priority::default(), Priority(0));
    }
    #[test]
    fn an_entity_with_no_gate_passes() {
        // Absence means unconditional — a menu row or command that never
        // declared a `When` must not be filtered out.
        let mut world = World::new();
        let entity = world.spawn_empty().id();
        assert!(passes(&mut world, entity));
    }

    #[test]
    fn passes_evaluates_a_gate_in_place_and_leaves_it_attached() {
        // The component is detached to satisfy the borrow checker and put
        // back. Losing it would silently make the entity unconditional from
        // the second evaluation onward.
        let mut world = World::new();
        world.init_resource::<Playing>();
        let entity = world.spawn(When::new(is_playing)).id();

        assert!(!passes(&mut world, entity), "starts false");
        assert!(
            world.entity(entity).contains::<When>(),
            "the gate must survive its own evaluation"
        );

        world.resource_mut::<Playing>().0 = true;
        assert!(passes(&mut world, entity), "and still works after");
    }

    #[test]
    fn passes_initializes_a_gate_added_after_the_fact() {
        // A gate inserted at runtime has never been primed. `passes` does it,
        // so its owner does not have to remember.
        let mut world = World::new();
        world.init_resource::<Playing>();
        world.resource_mut::<Playing>().0 = true;
        let entity = world.spawn_empty().id();

        world.entity_mut(entity).insert(When::new(is_playing));

        assert!(
            passes(&mut world, entity),
            "an uninitialized gate must be primed, not treated as false"
        );
    }
}
