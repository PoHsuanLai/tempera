//! Arrow keys walk a dock page strip, along the strip's own axis.
//!
//! The chips carry `AutoDirectionalNavigation`; `ArrowKeyNavigationPlugin`
//! maps the keys. Which neighbour is "to the east" is decided from laid-out
//! rectangles, so this needs a real layout pass (see `support::layout_host`) —
//! a test on bare entities would pass or fail on edges it wrote itself.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput, NativeKey};
use bevy::input_focus::directional_navigation::DirectionalNavigationPlugin;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::prelude::*;
use bevy_tempera_dock::page::{ActivePage, Page, PageId, PageOrder};
use bevy_tempera_dock::page_strip::{PageChip, PageStrip, PageStripLayout};
use bevy_tempera_dock::{Axis, TemperaDockPlugin};
use bevy_tempera_widgets::directional::ArrowKeyNavigationPlugin;

use super::support::layout_host;

fn strip_app(axis: Axis, n: usize) -> (App, Vec<Entity>) {
    let mut app = layout_host(800.0, 600.0, 1.0);
    app.add_plugins((
        TemperaDockPlugin,
        DirectionalNavigationPlugin,
        ArrowKeyNavigationPlugin,
    ));
    let pane = app.world_mut().spawn(ActivePage::none()).id();
    for i in 0..n {
        app.world_mut().spawn((
            Page,
            PageId::from(format!("page{i}")),
            PageOrder(i as i32 * 10),
            ChildOf(pane),
        ));
    }
    app.world_mut().spawn((
        PageStrip(pane),
        PageStripLayout {
            axis,
            thickness: 24.0,
            ..default()
        },
        Node {
            width: Val::Px(300.0),
            height: Val::Px(300.0),
            ..default()
        },
    ));
    for _ in 0..4 {
        app.update();
    }
    let mut chips: Vec<(i32, Entity)> = app
        .world_mut()
        .query::<(Entity, &PageChip)>()
        .iter(app.world())
        .map(|(e, c)| {
            let order = c.page.as_str().trim_start_matches("page").parse().unwrap();
            (order, e)
        })
        .collect();
    chips.sort();
    (app, chips.into_iter().map(|(_, e)| e).collect())
}

fn press(app: &mut App, focused: Entity, key: KeyCode) {
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<Window>>()
        .iter(app.world())
        .next()
        .unwrap();
    app.world_mut().trigger(FocusedInput::new(
        focused,
        KeyboardInput {
            key_code: key,
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        },
        window,
    ));
    app.update();
}

fn focused(app: &App) -> Option<Entity> {
    app.world().resource::<InputFocus>().get()
}

fn walk(axis: Axis, forward: KeyCode, back: KeyCode, across: [KeyCode; 2]) {
    let (mut app, chips) = strip_app(axis, 3);
    assert_eq!(chips.len(), 3, "{axis:?}: three chips");
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(chips[0], FocusCause::Navigated);

    press(&mut app, chips[0], forward);
    assert_eq!(focused(&app), Some(chips[1]), "{axis:?}: forward 1");
    press(&mut app, chips[1], forward);
    assert_eq!(focused(&app), Some(chips[2]), "{axis:?}: forward 2");
    press(&mut app, chips[2], back);
    assert_eq!(focused(&app), Some(chips[1]), "{axis:?}: back");

    // The other axis has no neighbour in a single-line strip: focus stays.
    for key in across {
        press(&mut app, chips[1], key);
        assert_eq!(
            focused(&app),
            Some(chips[1]),
            "{axis:?}: {key:?} is across the strip"
        );
    }
}

#[test]
fn arrows_walk_a_row_strip_left_and_right() {
    walk(
        Axis::Row,
        KeyCode::ArrowRight,
        KeyCode::ArrowLeft,
        [KeyCode::ArrowUp, KeyCode::ArrowDown],
    );
}

#[test]
fn arrows_walk_a_column_strip_up_and_down() {
    walk(
        Axis::Column,
        KeyCode::ArrowDown,
        KeyCode::ArrowUp,
        [KeyCode::ArrowLeft, KeyCode::ArrowRight],
    );
}
