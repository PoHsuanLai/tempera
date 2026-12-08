//! Where the toast stack lands, with a real layout pass and **no window**.
//!
//! The stack hangs from one absolutely positioned root at the corner
//! `ToastConfig::position` names, and offsets each toast by the measured height
//! of the toasts newer than it. The app below has a camera with a fabricated
//! render target and no `Window` entity at all: if the stack still needed the
//! primary window, nothing would be placed.

use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_tempera::toast::{
    ToastConfig, ToastPosition, ToastSpec, ToastStackRoot, ToastStylePlugin,
};

use super::layout_containment::layout_app;

fn toast_app() -> App {
    let mut app = layout_app();
    app.add_plugins(bevy::time::TimePlugin)
        .add_plugins(bevy::asset::AssetPlugin::default())
        .add_plugins(bevy::text::TextPlugin)
        .add_plugins(bevy::input::InputPlugin)
        .add_plugins(bevy_tempera::theme::TemperaThemePlugin)
        .add_plugins(ToastStylePlugin)
        // A fixed frame time, so the slide transition settles in a known number of
        // frames.
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(16),
        ));
    app.update();
    app
}

fn rect(app: &App, e: Entity) -> (Vec2, Vec2) {
    let c = app
        .world()
        .get::<UiGlobalTransform>(e)
        .expect("laid out")
        .translation;
    let half = app.world().get::<ComputedNode>(e).expect("laid out").size() * 0.5;
    (c - half, c + half)
}

fn spawn(app: &mut App, message: &str) -> Entity {
    let toast = {
        let mut commands = app.world_mut().commands();
        ToastSpec::new(message).spawn(&mut commands)
    };
    // Build the body, then lay it out, then let the stack read the sizes.
    for _ in 0..4 {
        app.update();
    }
    toast
}

#[test]
fn the_stack_is_placed_without_a_window() {
    let mut app = toast_app();
    assert_eq!(
        app.world_mut().query::<&Window>().iter(app.world()).count(),
        0,
        "this test has no window"
    );
    let first = spawn(&mut app, "first");
    let second = spawn(&mut app, "second");
    for _ in 0..120 {
        app.update(); // let the slide settle
    }

    let margin = app
        .world()
        .resource::<bevy_tempera::theme::Tokens>()
        .scale
        .at(bevy_tempera::theme::Step::new(4))
        .get();
    let (_, first_max) = rect(&app, first);
    let (second_min, second_max) = rect(&app, second);
    let width = app.world().resource::<ToastConfig>().width;

    // Bottom-right of a 1000x1000 target; the newest is at the corner.
    assert!((second_max.x - (1000.0 - margin)).abs() < 1.0, "right edge");
    assert!(
        (second_max.y - (1000.0 - margin)).abs() < 1.0,
        "bottom edge"
    );
    assert!((second_max.x - second_min.x - width).abs() < 1.0, "width");
    assert!(
        first_max.y <= second_min.y,
        "the older toast sits above the newer, not overlapping: {first_max:?} vs {second_min:?}"
    );
    assert!(
        (first_max.y - second_min.y).abs() < 20.0,
        "separated by the gap, derived from the measured height"
    );
}

#[test]
fn the_corner_follows_the_config() {
    let mut app = toast_app();
    app.world_mut().resource_mut::<ToastConfig>().position = ToastPosition::TopLeft;
    let toast = spawn(&mut app, "hello");
    for _ in 0..120 {
        app.update();
    }
    let (min, _) = rect(&app, toast);
    assert!(min.x >= 0.0 && min.x < 40.0, "left edge: {min:?}");
    assert!(min.y >= 0.0 && min.y < 40.0, "top edge: {min:?}");
}

#[test]
fn the_centre_positions_centre_on_the_render_target() {
    let mut app = toast_app();
    app.world_mut().resource_mut::<ToastConfig>().position = ToastPosition::BottomCenter;
    let toast = spawn(&mut app, "hello");
    for _ in 0..120 {
        app.update();
    }
    let (min, max) = rect(&app, toast);
    assert!(
        ((min.x + max.x) * 0.5 - 500.0).abs() < 1.0,
        "{min:?} {max:?}"
    );
}

#[test]
fn there_is_exactly_one_stack_root() {
    let mut app = toast_app();
    spawn(&mut app, "a");
    spawn(&mut app, "b");
    let roots = app
        .world_mut()
        .query_filtered::<Entity, With<ToastStackRoot>>()
        .iter(app.world())
        .count();
    assert_eq!(roots, 1);
}
