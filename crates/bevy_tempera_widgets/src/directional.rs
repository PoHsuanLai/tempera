//! Arrow-key directional navigation, as an opt-in helper.
//!
//! Bevy 0.20's `bevy_input_focus::directional_navigation` is a *framework*, not
//! a behaviour: it keeps a navigation graph ([`DirectionalNavigationMap`]) and
//! moves [`InputFocus`] when asked (`navigate(CompassOctant)`), and `bevy_ui`
//! adds [`AutoDirectionalNavigation`] to derive the edges from layout. **Nothing
//! maps a key or a gamepad stick to a direction, and `DefaultPlugins` does not
//! add the plugin.** Both are the host's, because what an arrow key means (move
//! a caret, scrub a slider, move focus) is an application decision. See
//! `docs/design/002-bevy-native-architecture.md`.
//!
//! This module is the smallest useful host-side wiring for the common case of
//! keyboard arrows, and tempera does **not** add it for you:
//!
//! ```ignore
//! use bevy::input_focus::directional_navigation::DirectionalNavigationPlugin;
//! use bevy_tempera_widgets::directional::ArrowKeyNavigationPlugin;
//!
//! app.add_plugins((DirectionalNavigationPlugin, ArrowKeyNavigationPlugin));
//! // and mark what should take part:
//! commands.spawn((Button, AutoDirectionalNavigation::default(), /* ... */));
//! ```
//!
//! # What it does
//!
//! When a key event reaches the focused entity and that entity carries
//! [`AutoDirectionalNavigation`], an arrow key moves focus to the best
//! neighbour in that direction (manual edges first, then layout-derived) and
//! consumes the event. Opt-in per entity, so a text field or a slider that
//! wants its arrows never loses them.
//!
//! A [`Tab`] inside a [`TabList`] already handles the arrows along its own
//! axis (it moves focus and, with `TabActivation::Automatic`, the selection),
//! so those keys are left to it; the *other* axis navigates directionally,
//! which is how a vertical settings sidebar reaches the content beside it.
//!
//! tempera marks its own toolbar-like parts (the dock's page-strip chips, the
//! settings sidebar entries). Gamepad or other bindings call
//! `AutoDirectionalNavigator::navigate` the same way this does.
//!
//! [`DirectionalNavigationMap`]: bevy::input_focus::directional_navigation::DirectionalNavigationMap
//! [`InputFocus`]: bevy::input_focus::InputFocus
//! [`AutoDirectionalNavigation`]: bevy::ui::auto_directional_navigation::AutoDirectionalNavigation

use bevy::app::{App, Plugin};
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::directional_navigation::DirectionalNavigationPlugin;
use bevy::input_focus::{FocusedInput, InputFocusVisible};
use bevy::math::CompassOctant;
use bevy::prelude::*;
use bevy::ui::auto_directional_navigation::{AutoDirectionalNavigation, AutoDirectionalNavigator};
use bevy::ui_widgets::{ControlOrientation, Tab, TabList};

/// Maps the arrow keys to directional focus navigation for entities carrying
/// [`AutoDirectionalNavigation`].
///
/// Not part of [`TemperaWidgetsPlugin`](crate::TemperaWidgetsPlugin): it is
/// the host's input policy. Requires Bevy's `DirectionalNavigationPlugin`
/// (checked in `finish`).
#[derive(Default)]
pub struct ArrowKeyNavigationPlugin;

impl Plugin for ArrowKeyNavigationPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(navigate_on_arrow_key);
    }

    fn finish(&self, app: &mut App) {
        assert!(
            app.is_plugin_added::<DirectionalNavigationPlugin>(),
            "ArrowKeyNavigationPlugin requires bevy::input_focus::directional_navigation::\
             DirectionalNavigationPlugin: bevy_tempera never adds a Bevy plugin on the host's behalf",
        );
    }
}

/// The compass direction an arrow key means.
pub fn arrow_direction(key: KeyCode) -> Option<CompassOctant> {
    match key {
        KeyCode::ArrowUp => Some(CompassOctant::North),
        KeyCode::ArrowDown => Some(CompassOctant::South),
        KeyCode::ArrowLeft => Some(CompassOctant::West),
        KeyCode::ArrowRight => Some(CompassOctant::East),
        _ => None,
    }
}

/// Whether `key` is along `orientation` (left/right is horizontal).
fn along(key: KeyCode, orientation: ControlOrientation) -> bool {
    match orientation {
        ControlOrientation::Horizontal => matches!(key, KeyCode::ArrowLeft | KeyCode::ArrowRight),
        ControlOrientation::Vertical => matches!(key, KeyCode::ArrowUp | KeyCode::ArrowDown),
    }
}

fn navigate_on_arrow_key(
    mut input: On<FocusedInput<KeyboardInput>>,
    participants: Query<(), With<AutoDirectionalNavigation>>,
    tabs: Query<&ChildOf, With<Tab>>,
    lists: Query<&TabList>,
    mut navigator: AutoDirectionalNavigator,
    mut focus_visible: ResMut<InputFocusVisible>,
) {
    let event = &input.input;
    if event.state != ButtonState::Pressed || !participants.contains(input.focused_entity) {
        return;
    }
    let Some(direction) = arrow_direction(event.key_code) else {
        return;
    };
    // A tab handles the arrows along its own list's axis.
    if let Ok(parent) = tabs.get(input.focused_entity)
        && let Ok(list) = lists.get(parent.parent())
        && along(event.key_code, list.orientation)
    {
        return;
    }
    if navigator.navigate(direction).is_ok() {
        focus_visible.0 = true;
        input.propagate(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::keyboard::Key;
    use bevy::input_focus::directional_navigation::DirectionalNavigationMap;
    use bevy::input_focus::{InputDispatchPlugin, InputFocus, InputFocusPlugin};
    use bevy::window::{PrimaryWindow, Window};

    fn app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((
            bevy::input::InputPlugin,
            InputFocusPlugin,
            InputDispatchPlugin,
            DirectionalNavigationPlugin,
            ArrowKeyNavigationPlugin,
        ));
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.update();
        (app, window)
    }

    fn press(app: &mut App, window: Entity, focused: Entity, key_code: KeyCode) {
        app.world_mut().trigger(FocusedInput::new(
            focused,
            KeyboardInput {
                key_code,
                logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window,
            },
            window,
        ));
        app.update();
    }

    #[test]
    fn an_arrow_key_moves_focus_along_a_manual_edge() {
        let (mut app, window) = app();
        let a = app
            .world_mut()
            .spawn(AutoDirectionalNavigation::default())
            .id();
        let b = app
            .world_mut()
            .spawn(AutoDirectionalNavigation::default())
            .id();
        app.world_mut()
            .resource_mut::<DirectionalNavigationMap>()
            .add_edge(a, b, CompassOctant::East);
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(a, bevy::input_focus::FocusCause::Navigated);

        press(&mut app, window, a, KeyCode::ArrowRight);

        assert_eq!(app.world().resource::<InputFocus>().get(), Some(b));
    }

    #[test]
    fn an_entity_that_did_not_opt_in_keeps_its_arrows() {
        // A text field or slider owns its arrows; navigation must not steal
        // them just because a neighbour exists.
        let (mut app, window) = app();
        let a = app.world_mut().spawn_empty().id();
        let b = app
            .world_mut()
            .spawn(AutoDirectionalNavigation::default())
            .id();
        app.world_mut()
            .resource_mut::<DirectionalNavigationMap>()
            .add_edge(a, b, CompassOctant::East);
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(a, bevy::input_focus::FocusCause::Navigated);

        press(&mut app, window, a, KeyCode::ArrowRight);

        assert_eq!(app.world().resource::<InputFocus>().get(), Some(a));
    }

    #[test]
    fn a_tab_keeps_the_arrows_along_its_own_list() {
        let (mut app, window) = app();
        let list = app
            .world_mut()
            .spawn(TabList {
                orientation: ControlOrientation::Vertical,
                ..default()
            })
            .id();
        let tab = app
            .world_mut()
            .spawn((Tab, AutoDirectionalNavigation::default(), ChildOf(list)))
            .id();
        let beside = app
            .world_mut()
            .spawn(AutoDirectionalNavigation::default())
            .id();
        let map = |app: &mut App| {
            let mut m = app.world_mut().resource_mut::<DirectionalNavigationMap>();
            m.add_edge(tab, beside, CompassOctant::East);
            m.add_edge(tab, beside, CompassOctant::South);
        };
        map(&mut app);
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(tab, bevy::input_focus::FocusCause::Navigated);

        press(&mut app, window, tab, KeyCode::ArrowDown);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(tab),
            "Down is the list's own axis: the tab strip handles it, not this"
        );

        press(&mut app, window, tab, KeyCode::ArrowRight);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(beside),
            "Right crosses the list's axis and navigates directionally"
        );
    }
}
