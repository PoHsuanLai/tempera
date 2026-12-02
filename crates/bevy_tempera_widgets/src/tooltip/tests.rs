//! Run with no theme plugin: behaviour alone.

use std::time::Duration;

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::camera::NormalizedRenderTarget;
use bevy::picking::backend::HitData;
use bevy::picking::events::{PointerOut, PointerOver};
use bevy::picking::pointer::{Location, PointerId};
use bevy::time::TimeUpdateStrategy;

use super::*;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(crate::TemperaWidgetsPlugin)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )));
    app.update();
    app
}

fn pointer() -> bevy::picking::events::Pointer {
    bevy::picking::events::Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::ZERO,
        },
    )
}

fn hit() -> HitData {
    HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
}

fn enter(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerOver {
        entity,
        pointer: pointer(),
        hit: hit(),
    });
}

fn leave(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerOut {
        entity,
        pointer: pointer(),
        hit: hit(),
    });
}

fn popup_of(app: &App, anchor: Entity) -> Option<Entity> {
    app.world()
        .get::<TooltipOpen>(anchor)
        .map(TooltipOpen::popup)
}

#[test]
fn hover_then_the_delay_opens_a_popup() {
    let mut app = app();
    let anchor = app
        .world_mut()
        .spawn((Node::default(), Tooltip::new("Save").delay(250)))
        .id();

    enter(&mut app, anchor);
    app.update(); // 100ms
    assert!(popup_of(&app, anchor).is_none(), "opened before the delay");
    app.update(); // 200ms
    assert!(popup_of(&app, anchor).is_none(), "opened before the delay");
    app.update(); // 300ms
    app.update();

    let popup = popup_of(&app, anchor).expect("the delay has passed");
    let world = app.world();
    assert_eq!(world.get::<ChildOf>(popup).map(|c| c.0), Some(anchor));
    assert_eq!(
        world.get::<TooltipPopup>(popup).map(|p| p.target),
        Some(anchor)
    );
    assert!(world.get::<Popover>(popup).is_some(), "placement is Bevy's");
    assert!(world.get::<OverrideClip>(popup).is_some());
    let node = world.get::<AccessibilityNode>(popup).expect("a11y node");
    assert_eq!(node.role(), Role::Tooltip);
}

#[test]
fn leaving_closes_it_and_says_so() {
    let mut app = app();
    #[derive(Resource, Default)]
    struct Log(Vec<&'static str>);
    app.init_resource::<Log>()
        .add_observer(|_: On<TooltipOpened>, mut log: ResMut<Log>| log.0.push("opened"))
        .add_observer(|_: On<TooltipClosed>, mut log: ResMut<Log>| log.0.push("closed"));
    let anchor = app
        .world_mut()
        .spawn((Node::default(), Tooltip::new("Save")))
        .id();

    enter(&mut app, anchor);
    app.update();
    let popup = popup_of(&app, anchor).expect("zero delay opens at once");

    leave(&mut app, anchor);
    app.update();
    assert!(app.world().get_entity(popup).is_err(), "popup despawned");
    assert!(popup_of(&app, anchor).is_none());
    assert!(app.world().get::<TooltipHover>(anchor).is_none());
    assert_eq!(app.world().resource::<Log>().0, ["opened", "closed"]);
}

#[test]
fn a_popup_removed_by_another_route_does_not_reopen_while_hovered() {
    let mut app = app();
    let anchor = app
        .world_mut()
        .spawn((Node::default(), Tooltip::new("Save").delay(0)))
        .id();
    enter(&mut app, anchor);
    app.update();
    app.update();
    let popup = popup_of(&app, anchor).expect("open");

    // Something other than the pointer leaving (a click handler, say) removes it.
    app.world_mut().entity_mut(popup).despawn();
    for _ in 0..4 {
        app.update();
    }
    assert!(
        popup_of(&app, anchor).is_none(),
        "the lingering hover timer reopened the tooltip"
    );
}

#[test]
fn leaving_before_the_delay_never_opens() {
    let mut app = app();
    let anchor = app
        .world_mut()
        .spawn((Node::default(), Tooltip::new("Save").delay(500)))
        .id();
    enter(&mut app, anchor);
    app.update();
    leave(&mut app, anchor);
    for _ in 0..10 {
        app.update();
    }
    assert!(popup_of(&app, anchor).is_none());
}

#[test]
fn despawning_the_anchor_removes_the_popup() {
    let mut app = app();
    let anchor = app
        .world_mut()
        .spawn((Node::default(), Tooltip::new("Save")))
        .id();
    enter(&mut app, anchor);
    app.update();
    let popup = popup_of(&app, anchor).expect("open");

    app.world_mut().entity_mut(anchor).despawn();
    app.update();
    assert!(app.world().get_entity(popup).is_err());
}

#[test]
fn an_entity_without_a_tooltip_is_ignored() {
    let mut app = app();
    let plain = app.world_mut().spawn(Node::default()).id();
    enter(&mut app, plain);
    app.update();
    assert!(app.world().get::<TooltipHover>(plain).is_none());
}

#[test]
fn explicit_positions_prefer_their_side_then_the_mirror() {
    let p = placements(TooltipPosition::Left, 3.0);
    assert_eq!(p[0].side, PopoverSide::Left);
    assert_eq!(p[1].side, PopoverSide::Right);
    assert!(p.iter().all(|p| p.gap == 3.0));
    let auto = placements(TooltipPosition::Auto, 0.0);
    assert_eq!(
        auto.iter().take(4).map(|p| p.side).collect::<Vec<_>>(),
        [
            PopoverSide::Top,
            PopoverSide::Bottom,
            PopoverSide::Right,
            PopoverSide::Left
        ]
    );
}
