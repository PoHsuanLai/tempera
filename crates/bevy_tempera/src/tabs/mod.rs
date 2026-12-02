//! Tabs: a horizontal segmented switcher with an animated indicator, styled
//! on Bevy's headless `TabList` / `Tab`.
//!
//! Behaviour is Bevy's: click, Enter / Space, arrow keys, Home / End, the
//! roving tab index, `InteractionDisabled` handling and accessibility roles all
//! come from `bevy_ui_widgets`. tempera adds the look:
//!
//! - **Strip** ([`TabList`] + [`Tabs`] + [`SelectedTab`]): the selection is
//!   `SelectedTab(Option<Entity>)`. A user action emits
//!   `ValueChange<Option<Entity>>` from the strip; the app applies it, or opts
//!   in to [`tablist_self_update`] (part of [`crate::TemperaSelfUpdatePlugin`]).
//! - **Tabs** ([`Tab`]): direct children of the strip, as Bevy requires. Bevy
//!   mirrors the selection onto each as `bevy::ui::Selected`.
//! - **Indicator** ([`TabIndicator`]): a non-`Tab` child lerped toward the
//!   selected tab's position by `move_indicator`.
//!
//! ## Spawning
//!
//! ```ignore
//! let strip = spawn_tabs(&mut commands, &style, vec!["Files".into(), "Search".into()], 0);
//! commands.entity(strip).observe(
//!     |on: On<ValueChange<Option<Entity>>>, mut commands: Commands| {
//!         commands.entity(on.source).insert(SelectedTab(on.value));
//!     },
//! );
//! ```

use bevy::prelude::*;

mod components;
mod spawn;
mod systems;

pub use crate::self_update::tablist_self_update;
pub use bevy::ui_widgets::{SelectedTab, Tab, TabActivation, TabList};
pub use components::{TabIndicator, Tabs};
pub use spawn::{TabsStyle, spawn_tabs};

pub struct TabsPlugin;

impl Plugin for TabsPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<components::Tabs>();
        app.register_type::<components::TabIndicator>();
        // Behaviour (click, keys, a11y, `Selected`) is Bevy's `TabPlugin`, part
        // of `UiWidgetsPlugins`. Selection is applied by the app or by the
        // opt-in `tablist_self_update`; this plugin only paints.
        app.add_systems(
            Update,
            (
                systems::repaint_triggers
                    .run_if(systems::tabs_need_repaint)
                    .in_set(crate::TemperaSystems::Repaint),
                systems::move_indicator.in_set(crate::TemperaSystems::Sync),
            ),
        );
    }
}

#[cfg(test)]
mod styled_animation_tests {
    use super::*;
    use crate::theme::{StyledNode, ThemePlugin};

    /// A `StyledNode` on an animating widget must not fight its animation.
    ///
    /// This is the question that kept `slider`, `switch`, `tabs` and
    /// `tooltip` out of the first conversion pass. They write `left`, `top`,
    /// `width` and `border` every frame; `StyledNode` writes `padding`,
    /// gaps, `radius` and `height`. The sets look disjoint, but "looks
    /// disjoint" is exactly the kind of claim that should be a test — a
    /// later `.square()` on an animated part would silently start
    /// overwriting the animated `width` each time the theme moved.
    #[test]
    fn a_styled_tab_strip_leaves_the_indicator_alone() {
        let mut app = App::new();
        // Deliberately *without* `move_indicator`. The question is whether
        // `apply_styled_nodes` touches the animated fields, and running the
        // animation too would mask the answer — the indicator eases toward
        // its target every frame, so any assertion on `left` would move for
        // reasons that have nothing to do with the theme.
        app.add_plugins(ThemePlugin);

        // An indicator mid-animation, positioned by `move_indicator`.
        let strip = app
            .world_mut()
            .spawn((
                Tabs,
                StyledNode::new().height(crate::theme::ControlSize::Sm),
                Node::default(),
            ))
            .id();
        let indicator = app
            .world_mut()
            .spawn((
                TabIndicator,
                Node {
                    left: Val::Px(37.0),
                    width: Val::Px(64.0),
                    ..default()
                },
                ChildOf(strip),
            ))
            .id();
        app.update();

        // Move the theme: `apply_styled_nodes` runs over the strip.
        let coarse = crate::theme::ThemeConfig {
            density: crate::theme::Density::Spacious,
            ..default()
        };
        app.insert_resource(coarse)
            .insert_resource(coarse.build().expect("coherent"));
        app.update();

        let node = app.world().get::<Node>(indicator).unwrap();
        assert_eq!(
            (node.left, node.width),
            (Val::Px(37.0), Val::Px(64.0)),
            "a theme change moved fields the animation owns"
        );
        assert_eq!(
            app.world().get::<Node>(strip).unwrap().height,
            Val::Px(32.0),
            "the strip itself did follow the theme"
        );
    }
}

#[cfg(test)]
mod behaviour_tests {
    use std::time::Duration;

    use bevy::ecs::system::RunSystemOnce;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerClick};
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use bevy::time::TimeUpdateStrategy;
    use bevy::ui::{ComputedNode, InteractionDisabled, Selected};
    use bevy::ui_widgets::ValueChange;
    use bevy::window::{PrimaryWindow, WindowRef};

    use super::*;

    #[derive(Resource, Default)]
    struct Proposals(Vec<(Entity, Option<Entity>)>);

    /// A three-tab strip; returns `(app, strip, tabs)`.
    fn strip(self_update: bool) -> (App, Entity, [Entity; 3]) {
        let mut app = crate::test_support::host_app();
        app.add_plugins(crate::TemperaPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1)))
            .init_resource::<Proposals>()
            .add_observer(
                |on: On<ValueChange<Option<Entity>>>, mut p: ResMut<Proposals>| {
                    p.0.push((on.source, on.value));
                },
            );
        if self_update {
            app.add_plugins(crate::TemperaSelfUpdatePlugin);
        }
        let strip = app
            .world_mut()
            .run_system_once(|mut c: Commands, s: TabsStyle| {
                spawn_tabs(&mut c, &s, vec!["A".into(), "B".into(), "C".into()], 0)
            })
            .unwrap();
        app.update();
        let tabs = {
            let world = app.world_mut();
            let kids: Vec<Entity> = world
                .get::<Children>(strip)
                .unwrap()
                .iter()
                .filter(|c| world.get::<Tab>(*c).is_some())
                .collect();
            [kids[0], kids[1], kids[2]]
        };
        // Give each tab a 100px width so the indicator has somewhere to go.
        for tab in tabs {
            app.world_mut().entity_mut(tab).insert(ComputedNode {
                size: Vec2::new(100.0, 20.0),
                inverse_scale_factor: 1.0,
                ..default()
            });
        }
        app.update();
        (app, strip, tabs)
    }

    fn window(app: &mut App) -> Entity {
        app.world_mut()
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(app.world())
            .expect("primary window")
    }

    fn click(app: &mut App, target: Entity) {
        let window = window(app);
        let location = Location {
            target: bevy::camera::NormalizedRenderTarget::Window(
                WindowRef::Entity(window).normalize(Some(window)).unwrap(),
            ),
            position: Vec2::ZERO,
        };
        app.world_mut().trigger(PointerClick {
            entity: target,
            pointer: Pointer::new(PointerId::Mouse, location),
            button: PointerButton::Primary,
            hit: HitData::new(window, 0.0, None, None),
            duration: Duration::from_millis(10),
            count: 1,
        });
        app.update();
    }

    fn press(app: &mut App, focused: Entity, key_code: KeyCode) {
        let window = window(app);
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

    fn selected(app: &App, strip: Entity) -> Option<Entity> {
        app.world().get::<SelectedTab>(strip).unwrap().0
    }

    fn indicator_left(app: &mut App) -> f32 {
        let world = app.world_mut();
        let node = world
            .query_filtered::<&Node, With<TabIndicator>>()
            .single(world)
            .unwrap();
        match node.left {
            Val::Px(v) => v,
            other => panic!("indicator left is {other:?}"),
        }
    }

    #[test]
    fn the_initial_selection_is_marked_and_the_indicator_sits_under_it() {
        let (mut app, strip, tabs) = strip(false);
        assert_eq!(selected(&app, strip), Some(tabs[0]));
        assert!(app.world().get::<Selected>(tabs[0]).is_some());
        assert!(app.world().get::<Selected>(tabs[1]).is_none());
        assert_eq!(indicator_left(&mut app), super::spawn::INDICATOR_INSET);
    }

    #[test]
    fn without_self_update_a_click_proposes_and_changes_nothing() {
        let (mut app, strip, tabs) = strip(false);
        click(&mut app, tabs[1]);
        assert_eq!(
            app.world().resource::<Proposals>().0,
            [(strip, Some(tabs[1]))]
        );
        assert_eq!(selected(&app, strip), Some(tabs[0]));
        assert!(app.world().get::<Selected>(tabs[1]).is_none());
        assert_eq!(indicator_left(&mut app), super::spawn::INDICATOR_INSET);
    }

    #[test]
    fn with_self_update_a_click_selects_and_the_indicator_follows() {
        let (mut app, strip, tabs) = strip(true);
        click(&mut app, tabs[2]);
        app.update();
        assert_eq!(selected(&app, strip), Some(tabs[2]));
        assert!(app.world().get::<Selected>(tabs[2]).is_some());
        assert!(app.world().get::<Selected>(tabs[0]).is_none());
        assert_eq!(
            indicator_left(&mut app),
            super::spawn::INDICATOR_INSET + 200.0
        );
    }

    #[test]
    fn programmatic_selection_moves_the_indicator() {
        let (mut app, strip, tabs) = strip(false);
        app.world_mut()
            .entity_mut(strip)
            .insert(SelectedTab(Some(tabs[1])));
        app.update();
        app.update();
        assert!(app.world().get::<Selected>(tabs[1]).is_some());
        assert_eq!(
            indicator_left(&mut app),
            super::spawn::INDICATOR_INSET + 100.0
        );
    }

    #[test]
    fn arrow_keys_move_the_proposal_with_automatic_activation() {
        let (mut app, strip, tabs) = strip(false);
        app.world_mut().entity_mut(strip).insert(TabList {
            activation: TabActivation::Automatic,
            ..default()
        });
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(tabs[0], FocusCause::Navigated);
        press(&mut app, tabs[0], KeyCode::ArrowRight);
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(tabs[1]));
        press(&mut app, tabs[1], KeyCode::End);
        // Home lands on the selected tab: Bevy does not re-propose it.
        press(&mut app, tabs[2], KeyCode::Home);
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(tabs[0]));
        assert_eq!(
            app.world().resource::<Proposals>().0,
            [(strip, Some(tabs[1])), (strip, Some(tabs[2]))]
        );
        // Still the app's decision.
        assert_eq!(selected(&app, strip), Some(tabs[0]));
    }

    #[test]
    fn manual_arrow_keys_only_move_focus() {
        let (mut app, strip, tabs) = strip(false);
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(tabs[0], FocusCause::Navigated);
        press(&mut app, tabs[0], KeyCode::ArrowRight);
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(tabs[1]));
        assert!(app.world().resource::<Proposals>().0.is_empty());
        press(&mut app, tabs[1], KeyCode::Enter);
        assert_eq!(
            app.world().resource::<Proposals>().0,
            [(strip, Some(tabs[1]))]
        );
    }

    #[test]
    fn a_disabled_tab_is_skipped_and_cannot_be_clicked() {
        let (mut app, strip, tabs) = strip(false);
        app.world_mut()
            .entity_mut(tabs[1])
            .insert(InteractionDisabled);
        app.update();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(tabs[0], FocusCause::Navigated);
        press(&mut app, tabs[0], KeyCode::ArrowRight);
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(tabs[2]));
        click(&mut app, tabs[1]);
        assert!(app.world().resource::<Proposals>().0.is_empty());
        assert_eq!(selected(&app, strip), Some(tabs[0]));
    }
}
