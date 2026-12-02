//! The palette's keyboard path with Bevy's real `TextInput` in the field.
//!
//! `TextInput` consumes ArrowUp/ArrowDown (it moves its own caret) and stops
//! the event, so a handler on the palette *root* never sees them. The
//! behaviour has to act where the event arrives: on the focused input.

use bevy::ecs::system::SystemState;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::prelude::*;
use bevy::ui::Selected;
use bevy_tempera::command::{
    CommandActivated, CommandInput, CommandItem, CommandItemSpec, CommandSection, CommandStyle,
    CommandStylePlugin, spawn_command,
};

use super::support::host_app;

#[derive(Resource, Default)]
struct Activated(Vec<String>);

fn palette_app() -> (App, Entity, Entity) {
    let mut app = host_app();
    app.add_plugins(bevy_tempera::theme::TemperaThemePlugin)
        .add_plugins(bevy_tempera::kbd::KbdStylePlugin)
        .add_plugins(CommandStylePlugin);
    app.init_resource::<Activated>().add_observer(
        |on: On<CommandActivated>, mut log: ResMut<Activated>| log.0.push(on.id.clone()),
    );
    let world = app.world_mut();
    let mut state: SystemState<(Commands, CommandStyle)> = SystemState::new(world);
    let root = {
        let (mut commands, style) = state.get(world).expect("theme resources present");
        spawn_command(
            &mut commands,
            &style,
            "Search",
            vec![CommandSection::new("Files").items([
                CommandItemSpec::new("a").label("Alpha"),
                CommandItemSpec::new("b").label("Beta"),
                CommandItemSpec::new("c").label("Gamma"),
            ])],
        )
    };
    state.apply(world);
    for _ in 0..3 {
        app.update();
    }
    let input = app
        .world_mut()
        .query_filtered::<Entity, With<CommandInput>>()
        .single(app.world())
        .expect("one palette input");
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(input, FocusCause::Navigated);
    (app, root, input)
}

fn send(app: &mut App, input: Entity, code: KeyCode, repeat: bool) {
    let window = app.world_mut().spawn(Window::default()).id();
    app.world_mut().trigger(FocusedInput::new(
        input,
        KeyboardInput {
            key_code: code,
            logical_key: match code {
                KeyCode::ArrowDown => Key::ArrowDown,
                KeyCode::ArrowUp => Key::ArrowUp,
                _ => Key::Enter,
            },
            state: ButtonState::Pressed,
            text: None,
            repeat,
            window,
        },
        window,
    ));
    for _ in 0..3 {
        app.update();
    }
}

fn highlighted_label(app: &mut App) -> Option<String> {
    app.world_mut()
        .query_filtered::<&CommandItem, With<Selected>>()
        .iter(app.world())
        .next()
        .map(|i| i.label.clone())
}

#[test]
fn arrow_keys_move_the_highlight_while_the_text_input_has_focus() {
    let (mut app, _root, input) = palette_app();
    assert_eq!(highlighted_label(&mut app).as_deref(), Some("Alpha"));

    send(&mut app, input, KeyCode::ArrowDown, false);
    assert_eq!(highlighted_label(&mut app).as_deref(), Some("Beta"));

    send(&mut app, input, KeyCode::ArrowUp, false);
    assert_eq!(highlighted_label(&mut app).as_deref(), Some("Alpha"));
}

#[test]
fn enter_activates_once_and_ignores_key_repeat() {
    let (mut app, _root, input) = palette_app();
    send(&mut app, input, KeyCode::ArrowDown, false);

    send(&mut app, input, KeyCode::Enter, true);
    assert!(
        app.world().resource::<Activated>().0.is_empty(),
        "a held Enter must not activate"
    );

    send(&mut app, input, KeyCode::Enter, false);
    assert_eq!(app.world().resource::<Activated>().0, vec!["b".to_string()]);
}
