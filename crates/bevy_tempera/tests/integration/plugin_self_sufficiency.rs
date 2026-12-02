//! A plugin must bring what its own systems read.
//!
//! Every system tempera schedules is validated against the world before it
//! runs, and a missing `Res<T>` is a hard failure rather than an empty read. So
//! a plugin that adds a system reading `T` without inserting `T` does not
//! degrade — it panics on the consumer's first frame, in a system whose name is
//! hidden unless they happen to build with `bevy/debug`.
//!
//! Two such gaps shipped, and they are the reason this file exists:
//!
//! - `MenuTokens` had a `Default` and no `init_resource` call anywhere in the
//!   crate, while `paint_item_highlight` and `MenuStyle` both read it.
//! - `ContextMenuStylePlugin` added `InputDispatchPlugin` — which schedules
//!   `dispatch_focused_input` — but not `InputFocusPlugin`, which is what
//!   actually inserts the `InputFocus` those systems read.
//!
//! Both were invisible to the existing tests because those build worlds by
//! hand rather than by adding the plugin and running a frame. These add the
//! plugin the way a consumer does, then run frames.
//!
//! Since A2 the second gap is closed the other way round: tempera adds no Bevy
//! plugin, so `InputFocusPlugin` and friends are the *host's*, and
//! `TemperaPlugins` asserts they are there (see the last tests in this file).

use bevy_tempera::menu_tokens::MenuTokens;

use super::support::{bevy_prerequisites, headless_app, host_app, host_owned};

#[test]
fn the_context_menu_plugin_brings_its_own_menu_tokens() {
    let mut app = host_app();
    app.add_plugins(bevy_tempera::context_menu::ContextMenuStylePlugin);

    assert!(
        app.world().get_resource::<MenuTokens>().is_some(),
        "systems reading MenuTokens were scheduled but nothing inserted it"
    );
}

#[test]
fn a_host_app_survives_frames_with_the_context_menu_plugin() {
    // A resource can be present and a system still fail validation on
    // something else, so this runs the schedule rather than inspecting the
    // world.
    //
    // bevy's default error handler panics inside a task pool thread, which
    // surfaces here as the update itself panicking.
    let mut app = host_app();
    app.add_plugins((
        bevy_tempera::theme::TemperaThemePlugin,
        bevy_tempera::context_menu::ContextMenuStylePlugin,
    ));

    for _ in 0..3 {
        app.update();
    }
}

#[test]
fn a_host_app_survives_frames_with_the_whole_widget_set() {
    // `TemperaPlugins` is what a consumer actually adds, and it composes ~20
    // sub-plugins. Any one of them with a tempera-owned resource it forgot to
    // insert fails here.
    let mut app = host_app();
    app.add_plugins(bevy_tempera::TemperaPlugins);

    for _ in 0..3 {
        app.update();
    }
}

// --- The prerequisite assert -------------------------------------------------
//
// The assert runs in `Plugin::finish`, which `App::finish` (and `App::run`)
// calls once every plugin is built. That is what makes the order the host
// calls `add_plugins` in irrelevant, and these tests call `finish` the way
// `run` would.

#[test]
#[should_panic(
    expected = "TemperaPlugins requires DefaultPlugins (or UiWidgetsPlugins + InputFocusPlugin + InputDispatchPlugin)"
)]
fn temperaplugins_panics_without_bevys_widget_plugins() {
    let mut app = headless_app();
    host_owned(&mut app);
    app.add_plugins(bevy_tempera::TemperaPlugins);
    app.finish();
}

#[test]
#[should_panic(expected = "InputFocusPlugin")]
fn the_panic_names_the_missing_plugin() {
    let mut app = headless_app();
    host_owned(&mut app);
    app.add_plugins(bevy_tempera::TemperaPlugins);
    app.finish();
}

#[test]
#[should_panic(expected = "Missing: SvgPlugin")]
fn temperaplugins_panics_without_the_svg_plugin() {
    let mut app = headless_app();
    bevy_prerequisites(&mut app);
    app.add_plugins(bevy_feathers::FeathersPlugins)
        .add_plugins(bevy_tempera::TemperaPlugins);
    app.finish();
}

#[test]
#[should_panic(expected = "Missing: FeathersCorePlugin")]
fn temperaplugins_panics_without_feathers() {
    // Feathers owns the systems that paint `Theme*Color` from `UiTheme`;
    // without it every themed node keeps the default colour.
    let mut app = headless_app();
    bevy_prerequisites(&mut app);
    app.add_plugins(bevy_resvg::plugin::SvgPlugin)
        .add_plugins(bevy_tempera::TemperaPlugins);
    app.finish();
}

#[test]
fn the_host_owned_plugins_may_be_added_after_temperaplugins() {
    // Added *after* the group: a build-time assert would have fired already.
    let mut app = headless_app();
    app.add_plugins(bevy_tempera::TemperaPlugins);
    bevy_prerequisites(&mut app);
    host_owned(&mut app);
    app.finish();
}

#[test]
fn the_host_owned_plugins_may_be_added_before_temperaplugins() {
    let mut app = headless_app();
    host_owned(&mut app);
    bevy_prerequisites(&mut app);
    app.add_plugins(bevy_tempera::TemperaPlugins);
    app.finish();
}
