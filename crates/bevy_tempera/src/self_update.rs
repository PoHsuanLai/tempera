//! Opt-in self-update observers.
//!
//! tempera's widgets **propose, the app decides**. A click on a checkbox, a
//! drag on a slider or a pick in a select emits a `ValueChange<T>` (for
//! tabs, `ValueChange<Option<Entity>>`) and leaves
//! the widget's own state alone. Nothing here is registered by
//! [`TemperaPlugins`](crate::TemperaPlugins); applying a change is either your
//! code or one of these observers.
//!
//! This is the same split Bevy makes: `bevy_ui_widgets` ships
//! `checkbox_self_update`, `slider_self_update` and `radio_self_update` for
//! apps that want a widget to keep its own state, and registers none of them.
//!
//! # Handling a change yourself
//!
//! Do this when the value lives in your own model and the widget should show
//! it, or when a change needs confirming:
//!
//! ```ignore
//! commands.entity(checkbox).observe(
//!     |on: On<ValueChange<bool>>, mut commands: Commands, mut model: ResMut<Settings>| {
//!         if !model.may_toggle() {
//!             return; // declined: the checkbox stays as it is
//!         }
//!         model.enabled = on.value;
//!         match on.value {
//!             true => commands.entity(on.source).insert(Checked),
//!             false => commands.entity(on.source).remove::<Checked>(),
//!         };
//!     },
//! );
//! ```
//!
//! # Opting in to the old behaviour
//!
//! Add [`TemperaSelfUpdatePlugin`] to get every widget updating itself:
//!
//! ```ignore
//! app.add_plugins(TemperaPlugins)
//!     .add_plugins(TemperaSelfUpdatePlugin);
//! ```
//!
//! The observers are global: each applies to every widget of its kind. A host
//! that wants a widget kind to self-update but a particular widget to be
//! confirmed first should register the observers it wants one by one
//! (below) and handle the rest itself.
//!
//! | Widget | Observer | Applies to |
//! |---|---|---|
//! | checkbox, switch, multiple toggle group item | [`checkbox_self_update`] | `Checked` |
//! | slider | [`slider_self_update`] | `SliderValue` |
//! | single toggle group (radio) | [`radio_self_update`] | `Checked` on the group's buttons |
//! | number field | [`number_field_self_update`] | `NumberFieldValue` |
//! | select | [`select_self_update`] | `SelectValue` |
//! | tabs | [`tablist_self_update`] (skips a `TabList` with [`SelfUpdateOptOut`]) | `SelectedTab` |
//! | card header (a `Checkbox`) | [`checkbox_self_update`] | `Checked` on the header |
//! | toast | [`toast_self_update`], [`toast_dismiss_self_update`] | despawns the toast on `ToastExpired` / `ToastDismissed` |
//!
//! ```ignore
//! // only sliders and checkboxes apply themselves
//! app.add_observer(slider_self_update)
//!     .add_observer(checkbox_self_update);
//! ```

use bevy::prelude::*;
use bevy::ui_widgets::{SelectedTab, TabList, ValueChange};

pub use crate::number_field::number_field_self_update;
pub use crate::select::select_self_update;
pub use crate::slider::slider_self_update;
pub use crate::toast::{toast_dismiss_self_update, toast_self_update};
pub use bevy::ui_widgets::{checkbox_self_update, radio_self_update};
pub use bevy_tempera_widgets::SelfUpdateOptOut;

/// Apply a tab selection proposed by a [`TabList`], unless that list carries
/// [`SelfUpdateOptOut`].
///
/// Bevy's `tablist_self_update` stamps `SelectedTab` on *every* `TabList` that
/// proposes, so a widget that owns its own list (the settings sidebar, with
/// `SettingsSelfUpdate(false)`) could not opt out once the global observer was
/// registered. This is the same observer with that one check added, and what
/// [`TemperaSelfUpdatePlugin`] registers in its place.
pub fn tablist_self_update(
    change: On<ValueChange<Option<Entity>>>,
    tablists: Query<(), (With<TabList>, Without<SelfUpdateOptOut>)>,
    mut commands: Commands,
) {
    if tablists.contains(change.source) {
        commands
            .entity(change.source)
            .insert(SelectedTab(change.value));
    }
}

/// Registers every self-update observer: the checkbox/switch/card, slider,
/// radio group, number field, select, tabs and toast ones.
///
/// **Not** part of [`TemperaPlugins`](crate::TemperaPlugins). Without it, a
/// tempera widget emits its change event and does nothing else, so the app
/// must apply the change. Add this plugin for the convenient behaviour, or
/// register the individual observers (re-exported from this module and from
/// each widget's module) for only the widget kinds you want.
///
/// Add it at most once. It does not depend on `TemperaPlugins`, but it is only
/// useful alongside the widgets' own plugins.
///
/// ```ignore
/// App::new()
///     .add_plugins((DefaultPlugins, TabNavigationPlugin, CursorIconPlugin, SvgPlugin))
///     .add_plugins((TemperaPlugins, TemperaSelfUpdatePlugin))
///     .run();
/// ```
#[derive(Default)]
pub struct TemperaSelfUpdatePlugin;

impl Plugin for TemperaSelfUpdatePlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(checkbox_self_update)
            .add_observer(slider_self_update)
            .add_observer(radio_self_update)
            .add_observer(number_field_self_update)
            .add_observer(select_self_update)
            .add_observer(tablist_self_update)
            .add_observer(toast_self_update)
            .add_observer(toast_dismiss_self_update);
    }
}

#[cfg(test)]
mod tests {
    //! Per widget kind: without self-update, interaction emits the proposal and
    //! changes nothing; with [`TemperaSelfUpdatePlugin`], the state follows.

    use std::time::Duration;

    use bevy::ecs::system::RunSystemOnce;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use bevy::input_focus::FocusedInput;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerClick};
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use bevy::ui::Checked;
    use bevy::ui_widgets::{
        Activate, RadioButton, RadioGroup, SliderRange, SliderValue, ValueChange,
    };
    use bevy::window::{PrimaryWindow, WindowRef};

    use super::*;
    use crate::checkbox::{CheckboxStyle, spawn_checkbox};
    use crate::number_field::{
        NumberFieldKind, NumberFieldRange, NumberFieldValue, spawn_number_field,
    };
    use crate::select::{
        SelectButton, SelectDisplayText, SelectListBox, SelectOption, SelectStyle, SelectValue,
        spawn_select,
    };
    use crate::slider::{SliderStyle, spawn_slider};
    use crate::switch::{SwitchStyle, spawn_switch};
    use crate::tabs::{SelectedTab, Tab, TabsStyle, spawn_tabs};
    use crate::toggle_group::{
        ToggleGroupItem, ToggleGroupKind, ToggleGroupStyle, spawn_toggle_group,
    };

    /// Every `ValueChange<T>` seen, as `(source, value, is_final)`.
    #[derive(Resource)]
    struct Seen<T>(Vec<(Entity, T, bool)>);

    impl<T> Default for Seen<T> {
        fn default() -> Self {
            Self(Vec::new())
        }
    }

    fn record<T: Clone + Send + Sync + 'static>(app: &mut App) {
        app.init_resource::<Seen<T>>().add_observer(
            |on: On<ValueChange<T>>, mut seen: ResMut<Seen<T>>| {
                seen.0.push((on.source, on.value.clone(), on.is_final));
            },
        );
    }

    fn app(self_update: bool) -> App {
        let mut app = crate::test_support::host_app();
        app.add_plugins(crate::TemperaPlugins);
        if self_update {
            app.add_plugins(TemperaSelfUpdatePlugin);
        }
        record::<bool>(&mut app);
        record::<f32>(&mut app);
        record::<String>(&mut app);
        record::<Entity>(&mut app);
        app.update();
        app
    }

    fn click(app: &mut App, target: Entity) {
        let window = app
            .world_mut()
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(app.world())
            .expect("primary window");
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

    fn press(app: &mut App, target: Entity, key_code: KeyCode) {
        let window = app
            .world_mut()
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(app.world())
            .expect("primary window");
        let input = KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        };
        app.world_mut()
            .trigger(FocusedInput::new(target, input, window));
        app.update();
    }

    fn enter(app: &mut App, target: Entity) {
        press(app, target, KeyCode::Enter);
    }

    fn checked(app: &App, e: Entity) -> bool {
        app.world().get::<Checked>(e).is_some()
    }

    #[test]
    fn a_checkbox_proposes_and_does_not_check_itself() {
        let mut app = app(false);
        let cb = app
            .world_mut()
            .run_system_once(|mut c: Commands, s: CheckboxStyle| spawn_checkbox(&mut c, &s, false))
            .unwrap();
        app.update();
        click(&mut app, cb);
        assert_eq!(app.world().resource::<Seen<bool>>().0, [(cb, true, true)]);
        assert!(!checked(&app, cb), "no self-update: state unchanged");
    }

    #[test]
    fn a_checkbox_checks_itself_with_the_plugin() {
        let mut app = app(true);
        let cb = app
            .world_mut()
            .run_system_once(|mut c: Commands, s: CheckboxStyle| spawn_checkbox(&mut c, &s, false))
            .unwrap();
        app.update();
        click(&mut app, cb);
        assert!(checked(&app, cb));
        click(&mut app, cb);
        assert!(!checked(&app, cb));
    }

    #[test]
    fn an_app_can_handle_the_proposal_itself() {
        // The "confirm" shape: the app, not a tempera observer, applies it.
        let mut app = app(false);
        let cb = app
            .world_mut()
            .run_system_once(|mut c: Commands, s: CheckboxStyle| spawn_checkbox(&mut c, &s, false))
            .unwrap();
        app.world_mut().entity_mut(cb).observe(
            |on: On<ValueChange<bool>>, mut commands: Commands| {
                commands.entity(on.source).insert(Checked);
            },
        );
        app.update();
        click(&mut app, cb);
        assert!(checked(&app, cb));
    }

    #[test]
    fn a_switch_proposes_and_does_not_flip_itself() {
        for self_update in [false, true] {
            let mut app = app(self_update);
            let sw = app
                .world_mut()
                .run_system_once(|mut c: Commands, s: SwitchStyle| spawn_switch(&mut c, &s, false))
                .unwrap();
            app.update();
            click(&mut app, sw);
            assert_eq!(app.world().resource::<Seen<bool>>().0, [(sw, true, true)]);
            assert_eq!(checked(&app, sw), self_update);
        }
    }

    #[test]
    fn a_slider_proposes_and_does_not_move_itself() {
        for self_update in [false, true] {
            let mut app = app(self_update);
            let sl = app
                .world_mut()
                .run_system_once(|mut c: Commands, s: SliderStyle| {
                    spawn_slider(&mut c, &s, SliderRange::new(0.0, 10.0), SliderValue(5.0))
                })
                .unwrap();
            app.update();
            press(&mut app, sl, KeyCode::End);
            assert_eq!(app.world().resource::<Seen<f32>>().0, [(sl, 10.0, true)]);
            let want = if self_update { 10.0 } else { 5.0 };
            assert_eq!(app.world().get::<SliderValue>(sl).unwrap().0, want);
        }
    }

    #[test]
    fn a_radio_group_proposes_and_does_not_move_its_checked_marker() {
        for self_update in [false, true] {
            let mut app = app(self_update);
            let group = app
                .world_mut()
                .run_system_once(|mut c: Commands, s: ToggleGroupStyle| {
                    spawn_toggle_group(
                        &mut c,
                        &s,
                        ToggleGroupKind::Single,
                        vec![
                            ToggleGroupItem::new("A").selected(),
                            ToggleGroupItem::new("B"),
                        ],
                    )
                })
                .unwrap();
            app.update();
            let kids: Vec<Entity> = app
                .world()
                .get::<Children>(group)
                .unwrap()
                .iter()
                .filter(|c| app.world().get::<RadioButton>(*c).is_some())
                .collect();
            assert!(app.world().get::<RadioGroup>(group).is_some());
            let (a, b) = (kids[0], kids[1]);
            assert!(checked(&app, a) && !checked(&app, b), "initial state");

            click(&mut app, b);
            assert_eq!(
                app.world().resource::<Seen<Entity>>().0,
                [(group, b, true)],
                "the group proposes"
            );
            assert_eq!(
                (checked(&app, a), checked(&app, b)),
                if self_update {
                    (false, true)
                } else {
                    (true, false)
                }
            );
        }
    }

    fn spawn_number(app: &mut App) -> Entity {
        let field = app
            .world_mut()
            .run_system_once(
                |mut c: Commands, s: crate::number_field::NumberFieldStyle| {
                    spawn_number_field(
                        &mut c,
                        &s,
                        5.0,
                        NumberFieldRange {
                            min: 0.0,
                            max: 10.0,
                        },
                        3.0,
                    )
                },
            )
            .unwrap();
        app.update();
        field
    }

    fn stepper(app: &mut App, field: Entity, which: fn(&NumberFieldKind) -> bool) -> Entity {
        let world = app.world_mut();
        world
            .query::<(Entity, &NumberFieldKind, &ChildOf)>()
            .iter(world)
            .find(|(_, k, p)| p.0 == field && which(k))
            .map(|(e, _, _)| e)
            .expect("stepper")
    }

    fn value_of(app: &App, field: Entity) -> f32 {
        app.world().get::<NumberFieldValue>(field).unwrap().0
    }

    #[test]
    fn a_number_field_stepper_proposes_a_clamped_final_value() {
        for self_update in [false, true] {
            let mut app = app(self_update);
            let field = spawn_number(&mut app);
            let up = stepper(&mut app, field, |k| matches!(k, NumberFieldKind::Increment));
            app.world_mut().trigger(Activate { entity: up });
            app.update();
            assert_eq!(app.world().resource::<Seen<f32>>().0, [(field, 8.0, true)]);
            assert_eq!(value_of(&app, field), if self_update { 8.0 } else { 5.0 });

            // From 8 the next step would overshoot; the proposal is clamped.
            app.world_mut().trigger(Activate { entity: up });
            app.update();
            let seen = &app.world().resource::<Seen<f32>>().0;
            if self_update {
                assert_eq!(seen[1], (field, 10.0, true));
                assert_eq!(value_of(&app, field), 10.0);
            } else {
                assert_eq!(seen[1], (field, 8.0, true), "still relative to 5");
                assert_eq!(value_of(&app, field), 5.0);
            }
        }
    }

    fn type_into(app: &mut App, field: Entity, text: &str) {
        let inner = inner_of(app, field);
        app.world_mut()
            .get_mut::<crate::text_input::EditableText>(inner)
            .unwrap()
            .editor_mut()
            .set_text(text);
        app.update();
    }

    fn inner_of(app: &mut App, field: Entity) -> Entity {
        let world = app.world_mut();
        let surround = world
            .get::<Children>(field)
            .unwrap()
            .iter()
            .find(|c| world.get::<crate::text_input::TextInput>(*c).is_some())
            .expect("the text surround");
        world.get::<Children>(surround).unwrap()[0]
    }

    fn buffer(app: &App, inner: Entity) -> String {
        app.world()
            .get::<crate::text_input::EditableText>(inner)
            .unwrap()
            .value()
            .to_string()
    }

    #[test]
    fn typing_proposes_non_final_then_enter_commits_and_rolls_back() {
        let mut app = app(false);
        let field = spawn_number(&mut app);
        let inner = inner_of(&mut app, field);

        type_into(&mut app, field, "99");
        assert_eq!(
            app.world().resource::<Seen<f32>>().0,
            [(field, 10.0, false)],
            "clamped, non-final"
        );
        assert_eq!(value_of(&app, field), 5.0, "typing never writes the value");
        assert_eq!(buffer(&app, inner), "99", "the buffer shows what was typed");

        enter(&mut app, inner);
        let seen = &app.world().resource::<Seen<f32>>().0;
        assert_eq!(seen[1], (field, 10.0, true), "Enter commits");
        assert_eq!(value_of(&app, field), 5.0, "the app did not apply it");
        assert_eq!(
            buffer(&app, inner),
            "5",
            "rolled back to the committed value"
        );
    }

    #[test]
    fn typing_follows_through_with_the_plugin() {
        let mut app = app(true);
        let field = spawn_number(&mut app);
        let inner = inner_of(&mut app, field);
        type_into(&mut app, field, "7");
        assert_eq!(value_of(&app, field), 7.0);
        enter(&mut app, inner);
        assert_eq!(value_of(&app, field), 7.0);
        assert_eq!(buffer(&app, inner), "7");
    }

    #[test]
    fn losing_focus_commits_a_number_field_edit() {
        let mut app = app(false);
        let field = spawn_number(&mut app);
        let inner = inner_of(&mut app, field);
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .set(inner, bevy::input_focus::FocusCause::Pressed);
        app.update();
        type_into(&mut app, field, "2");
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .clear();
        app.update();
        let seen = &app.world().resource::<Seen<f32>>().0;
        assert_eq!(seen.last().copied(), Some((field, 2.0, true)));
        assert_eq!(buffer(&app, inner), "5");
    }

    #[test]
    fn a_malformed_buffer_rolls_back_to_the_committed_value() {
        let mut app = app(false);
        let field = spawn_number(&mut app);
        let inner = inner_of(&mut app, field);
        type_into(&mut app, field, "1.2.3");
        assert_eq!(buffer(&app, inner), "5");
        assert!(app.world().resource::<Seen<f32>>().0.is_empty());
        assert_eq!(value_of(&app, field), 5.0);
    }

    #[test]
    fn a_select_proposes_the_option_id_and_does_not_change_itself() {
        for self_update in [false, true] {
            let mut app = app(self_update);
            let options = vec![
                SelectOption {
                    id: "a".into(),
                    label: "Alpha".into(),
                },
                SelectOption {
                    id: "b".into(),
                    label: "Beta".into(),
                },
            ];
            let sel = app
                .world_mut()
                .run_system_once(move |mut c: Commands, s: SelectStyle| {
                    spawn_select(&mut c, &s, options.clone(), "a")
                })
                .unwrap();
            app.update();
            // Open it as a click would, then pick the next option from the
            // keyboard: Arrow Down, Enter.
            let button = {
                let world = app.world_mut();
                let kids = world.get::<Children>(sel).unwrap().to_vec();
                kids.into_iter()
                    .find(|c| world.get::<SelectButton>(*c).is_some())
                    .unwrap()
            };
            app.world_mut().trigger(Activate { entity: button });
            app.update();
            app.update();
            let list = app
                .world_mut()
                .query_filtered::<Entity, With<SelectListBox>>()
                .single(app.world())
                .expect("the select opened");
            press(&mut app, list, KeyCode::ArrowDown);
            press(&mut app, list, KeyCode::Enter);
            app.update();
            assert_eq!(
                app.world().resource::<Seen<String>>().0,
                [(sel, "b".to_string(), true)]
            );
            let want = if self_update { "b" } else { "a" };
            assert_eq!(app.world().get::<SelectValue>(sel).unwrap().0, want);
            let label = {
                let world = app.world_mut();
                let kid = world
                    .get::<Children>(sel)
                    .unwrap()
                    .iter()
                    .flat_map(|c| world.get::<Children>(c).into_iter().flatten().copied())
                    .find(|c| world.get::<SelectDisplayText>(*c).is_some())
                    .unwrap();
                world.get::<Text>(kid).unwrap().0.clone()
            };
            assert_eq!(label, if self_update { "Beta" } else { "Alpha" });
        }
    }

    #[test]
    fn a_tab_proposes_and_does_not_switch_itself() {
        for self_update in [false, true] {
            let mut app = app(self_update);
            app.init_resource::<Seen<Option<Entity>>>().add_observer(
                |on: On<ValueChange<Option<Entity>>>, mut seen: ResMut<Seen<Option<Entity>>>| {
                    seen.0.push((on.source, on.value, on.is_final));
                },
            );
            let tabs = app
                .world_mut()
                .run_system_once(|mut c: Commands, s: TabsStyle| {
                    spawn_tabs(&mut c, &s, vec!["A".into(), "B".into()], 0)
                })
                .unwrap();
            app.update();
            let (first, second) = {
                let world = app.world_mut();
                let kids = world.get::<Children>(tabs).unwrap().to_vec();
                let mut it = kids.into_iter().filter(|c| world.get::<Tab>(*c).is_some());
                (it.next().unwrap(), it.next().unwrap())
            };
            click(&mut app, second);
            assert_eq!(
                app.world().resource::<Seen<Option<Entity>>>().0,
                [(tabs, Some(second), true)]
            );
            assert_eq!(
                app.world().get::<SelectedTab>(tabs).unwrap().0,
                Some(if self_update { second } else { first })
            );
        }
    }

    #[test]
    fn a_number_field_change_does_not_turn_it_into_a_slider() {
        // Bevy's `slider_self_update` stamps a `SliderValue` on whatever entity
        // a `ValueChange<f32>` names; tempera's ignores non-sliders.
        let mut app = app(true);
        let field = spawn_number(&mut app);
        let up = stepper(&mut app, field, |k| matches!(k, NumberFieldKind::Increment));
        app.world_mut().trigger(Activate { entity: up });
        app.update();
        assert_eq!(value_of(&app, field), 8.0);
        assert!(app.world().get::<SliderValue>(field).is_none());
    }

    #[test]
    fn the_plugin_is_not_part_of_the_umbrella() {
        let app = app(false);
        assert!(!app.is_plugin_added::<TemperaSelfUpdatePlugin>());
    }
}
