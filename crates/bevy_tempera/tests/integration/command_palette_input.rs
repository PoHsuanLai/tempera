//! The command palette's text field against `bevy_tempera_input`'s dispatcher.
//!
//! Typing `s` in the palette's search box must not run the command bound to
//! bare `S`; `Ctrl/Cmd+S` still should, as in an editor. The dispatcher decides
//! this from `InputFocus` pointing at an `EditableText`, so the test uses the
//! palette's *real* spawned input rather than a bare marker entity, and real
//! `KeyboardInput` messages through `InputPlugin`.

use bevy::ecs::system::SystemState;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy_tempera::command::{
    CommandInput, CommandItemSpec, CommandSection, CommandStyle, CommandStylePlugin, spawn_command,
};
use bevy_tempera_input::chord::{cmd as cmd_chord, key};
use bevy_tempera_input::{
    AppCommandExt, Command, CommandLabel, Keybind, TemperaInputPlugin, cmd, on_press,
};

use super::support::host_app;

#[derive(Resource, Default)]
struct Fired(Vec<&'static str>);

struct Bare;
impl Command for Bare {
    const ID: &'static str = "test.bare";
}
struct Chorded;
impl Command for Chorded {
    const ID: &'static str = "test.chord";
}

fn app_with_palette() -> (App, Entity) {
    let mut app = host_app();
    app.add_plugins((
        bevy_tempera::theme::TemperaThemePlugin,
        bevy_tempera::kbd::KbdStylePlugin,
        CommandStylePlugin,
        TemperaInputPlugin,
    ))
    .init_resource::<Fired>();
    app.spawn_command(cmd::<Bare>((
        CommandLabel::new("bare"),
        Keybind(key(KeyCode::KeyS)),
        on_press(|w: &mut World| w.resource_mut::<Fired>().0.push("bare")),
    )));
    app.spawn_command(cmd::<Chorded>((
        CommandLabel::new("chord"),
        Keybind(cmd_chord(KeyCode::KeyS)),
        on_press(|w: &mut World| w.resource_mut::<Fired>().0.push("chord")),
    )));

    let world = app.world_mut();
    let mut state: SystemState<(Commands, CommandStyle)> = SystemState::new(world);
    {
        let (mut commands, style) = state.get(world).expect("theme resources present");
        spawn_command(
            &mut commands,
            &style,
            "Search",
            vec![CommandSection::new("Files").items([CommandItemSpec::new("a").label("Alpha")])],
        );
    }
    state.apply(world);
    for _ in 0..3 {
        app.update();
    }
    let input = app
        .world_mut()
        .query_filtered::<Entity, With<CommandInput>>()
        .single(app.world())
        .expect("one palette input");
    (app, input)
}

/// Press (and hold) the keys of a chord in one frame, then release.
fn tap(app: &mut App, keys: &[KeyCode]) {
    let window = app.world_mut().spawn(Window::default()).id();
    let send = |app: &mut App, state: ButtonState, keys: &[KeyCode]| {
        for k in keys {
            app.world_mut().write_message(KeyboardInput {
                key_code: *k,
                logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
                state,
                text: None,
                repeat: false,
                window,
            });
        }
        app.update();
    };
    send(app, ButtonState::Pressed, keys);
    send(app, ButtonState::Released, keys);
}

#[test]
fn a_bare_key_command_does_not_fire_while_the_palette_input_has_focus() {
    let (mut app, input) = app_with_palette();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(input, FocusCause::Navigated);

    tap(&mut app, &[KeyCode::KeyS]);

    assert!(
        app.world().resource::<Fired>().0.is_empty(),
        "typing `s` into the palette ran the `s` command: {:?}",
        app.world().resource::<Fired>().0
    );
}

#[test]
fn a_cmd_chord_fires_while_the_palette_input_has_focus() {
    let (mut app, input) = app_with_palette();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(input, FocusCause::Navigated);

    tap(&mut app, &cmd_chord(KeyCode::KeyS).keys());

    assert_eq!(app.world().resource::<Fired>().0, ["chord"]);
}

#[test]
fn the_same_bare_key_fires_once_focus_leaves_the_input() {
    // The control: without it the first test would also pass if dispatch were
    // simply not running in this harness.
    let (mut app, _input) = app_with_palette();
    app.world_mut().resource_mut::<InputFocus>().clear();

    tap(&mut app, &[KeyCode::KeyS]);

    assert_eq!(app.world().resource::<Fired>().0, ["bare"]);
}
