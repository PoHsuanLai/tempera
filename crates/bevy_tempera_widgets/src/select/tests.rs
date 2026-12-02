//! Run with no theme plugin: behaviour alone.
//!
//! The rows come from a stand-in for the styled layer: an observer that turns
//! [`SelectPopupOpened`] into bare rows with [`insert_option_behavior`].

use std::time::Duration;

use bevy::camera::NormalizedRenderTarget;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocusPlugin};
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::time::TimeUpdateStrategy;
use bevy::ui::Pressed;
use bevy::ui_widgets::{Activate, ActiveDescendant, ButtonPlugin, ListBoxPlugin, MenuPlugin};

use super::*;

#[derive(Resource, Default)]
struct Proposed(Vec<(Entity, String)>);

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::input::InputPlugin)
        .add_plugins((InputFocusPlugin, MenuPlugin, ButtonPlugin, ListBoxPlugin))
        .add_plugins(crate::TemperaWidgetsPlugin)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            50,
        )))
        .init_resource::<Proposed>()
        .add_observer(dress)
        .add_observer(
            |on: On<ValueChange<String>>, mut proposed: ResMut<Proposed>| {
                proposed.0.push((on.source, on.value.clone()));
            },
        );
    app.update();
    app
}

/// What the styled layer does, minus the styling. There is no visibility
/// plugin here, so say what it would: tab navigation skips nodes that are not
/// inherited-visible.
fn dress(on: On<SelectPopupOpened>, mut commands: Commands) {
    commands
        .entity(on.list_box)
        .insert(InheritedVisibility::VISIBLE);
    for option in &on.options {
        let mut row = commands.spawn((
            Node::default(),
            InheritedVisibility::VISIBLE,
            ChildOf(on.list_box),
        ));
        insert_option_behavior(&mut row, option, option.id == on.value);
    }
}

fn options() -> Vec<SelectOption> {
    ["a", "b", "c"]
        .into_iter()
        .map(|id| SelectOption {
            id: id.into(),
            label: id.to_uppercase(),
        })
        .collect()
}

/// A select showing `b`, with its button. Returns (select, button).
fn spawn_select(app: &mut App) -> (Entity, Entity) {
    let select = app
        .world_mut()
        .spawn((
            Select,
            SelectValue("b".into()),
            SelectOptions(options()),
            Node::default(),
        ))
        .id();
    let button = app
        .world_mut()
        .spawn((SelectButton, Node::default(), ChildOf(select)))
        .id();
    app.update();
    (select, button)
}

fn step(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn count<C: Component>(app: &mut App) -> usize {
    app.world_mut()
        .query_filtered::<(), With<C>>()
        .iter(app.world())
        .count()
}

fn is_open(app: &mut App) -> bool {
    count::<SelectPopup>(app) == 1
}

fn click_button(app: &mut App, button: Entity) {
    app.world_mut().trigger(Activate { entity: button });
    step(app, 3);
}

fn list_box(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<SelectListBox>>()
        .single(app.world())
        .expect("an open select")
}

fn row(app: &mut App, id: &str) -> Entity {
    app.world_mut()
        .query::<(Entity, &OptionId)>()
        .iter(app.world())
        .find(|(_, o)| o.0 == id)
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("no row `{id}`"))
}

fn key(app: &mut App, focused: Entity, code: KeyCode, logical: Key) {
    let window = app.world_mut().spawn_empty().id();
    app.world_mut().trigger(FocusedInput::new(
        focused,
        KeyboardInput {
            key_code: code,
            logical_key: logical,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        },
        window,
    ));
    step(app, 2);
}

fn pointer() -> Pointer {
    Pointer::new(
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

fn proposed(app: &App) -> Vec<String> {
    app.world()
        .resource::<Proposed>()
        .0
        .iter()
        .map(|(_, v)| v.clone())
        .collect()
}

fn value(app: &App, select: Entity) -> String {
    app.world().get::<SelectValue>(select).unwrap().0.clone()
}

#[test]
fn the_button_opens_a_menu_popup_with_a_list_box_below_the_select() {
    let mut app = app();
    let (select, button) = spawn_select(&mut app);
    assert!(!is_open(&mut app));
    click_button(&mut app, button);
    assert!(is_open(&mut app));

    let popup = app
        .world_mut()
        .query_filtered::<Entity, With<SelectPopup>>()
        .single(app.world())
        .unwrap();
    assert_eq!(app.world().get::<ChildOf>(popup).unwrap().parent(), select);
    assert!(app.world().get::<MenuPopup>(popup).is_some());
    assert!(app.world().get::<OverrideClip>(popup).is_some());
    assert!(app.world().get::<GlobalZIndex>(popup).is_some());
    let popover = app.world().get::<Popover>(popup).unwrap();
    assert_eq!(popover.positions[0].side, PopoverSide::Bottom);
    assert!(
        popover.positions.iter().any(|p| p.side == PopoverSide::Top),
        "it can flip above"
    );
    assert_eq!(
        *app.world().get::<MenuFocusState>(popup).unwrap(),
        MenuFocusState::Open,
        "Bevy took the focus into it, so its focus-loss dismissal is live"
    );
}

#[test]
fn the_button_toggles() {
    let mut app = app();
    let (_, button) = spawn_select(&mut app);
    click_button(&mut app, button);
    assert!(is_open(&mut app));
    click_button(&mut app, button);
    assert!(!is_open(&mut app));
}

#[test]
fn arrow_down_on_the_button_opens_it() {
    let mut app = app();
    let (_, button) = spawn_select(&mut app);
    key(&mut app, button, KeyCode::ArrowDown, Key::ArrowDown);
    step(&mut app, 2);
    assert!(is_open(&mut app));
}

#[test]
fn rows_are_list_items_with_the_current_value_selected() {
    let mut app = app();
    let (_, button) = spawn_select(&mut app);
    click_button(&mut app, button);
    for id in ["a", "b", "c"] {
        let r = row(&mut app, id);
        assert!(app.world().get::<ListItem>(r).is_some());
        assert_eq!(app.world().get::<Selected>(r).is_some(), id == "b", "{id}");
    }
}

#[test]
fn reopening_highlights_the_current_value() {
    let mut app = app();
    let (select, button) = spawn_select(&mut app);
    click_button(&mut app, button);
    let list = list_box(&mut app);
    let b = row(&mut app, "b");
    assert_eq!(
        app.world().get::<ActiveDescendant>(list).unwrap().0,
        Some(b)
    );

    // Move off it and close without picking, then change the value elsewhere.
    key(&mut app, list, KeyCode::ArrowDown, Key::ArrowDown);
    key(&mut app, list, KeyCode::Escape, Key::Escape);
    assert!(!is_open(&mut app));
    app.world_mut().get_mut::<SelectValue>(select).unwrap().0 = "c".into();

    click_button(&mut app, button);
    let list = list_box(&mut app);
    let c = row(&mut app, "c");
    assert_eq!(
        app.world().get::<ActiveDescendant>(list).unwrap().0,
        Some(c)
    );
    assert!(app.world().get::<Selected>(c).is_some());
}

#[test]
fn an_arrow_key_and_enter_propose_the_option_id_and_close() {
    let mut app = app();
    let (select, button) = spawn_select(&mut app);
    click_button(&mut app, button);
    let list = list_box(&mut app);

    key(&mut app, list, KeyCode::ArrowDown, Key::ArrowDown);
    key(&mut app, list, KeyCode::Enter, Key::Enter);

    assert_eq!(proposed(&app), vec!["c".to_string()]);
    assert_eq!(app.world().resource::<Proposed>().0[0].0, select);
    assert!(!is_open(&mut app));
    assert_eq!(
        app.world()
            .resource::<bevy::input_focus::InputFocus>()
            .get(),
        Some(button),
        "focus returns to the button"
    );
}

#[test]
fn a_pick_does_not_write_the_value() {
    let mut app = app();
    let (select, button) = spawn_select(&mut app);
    click_button(&mut app, button);
    let list = list_box(&mut app);
    key(&mut app, list, KeyCode::ArrowUp, Key::ArrowUp);
    key(&mut app, list, KeyCode::Enter, Key::Enter);
    assert_eq!(proposed(&app), vec!["a".to_string()]);
    assert_eq!(value(&app, select), "b");
}

#[test]
fn with_self_update_a_pick_writes_the_value() {
    let mut app = app();
    app.add_observer(select_self_update);
    let (select, button) = spawn_select(&mut app);
    click_button(&mut app, button);
    let list = list_box(&mut app);
    key(&mut app, list, KeyCode::ArrowDown, Key::ArrowDown);
    key(&mut app, list, KeyCode::Enter, Key::Enter);
    assert_eq!(value(&app, select), "c");
}

#[test]
fn self_update_ignores_an_unknown_id() {
    let mut app = app();
    app.add_observer(select_self_update);
    let (select, _) = spawn_select(&mut app);
    app.world_mut().trigger(ValueChange {
        source: select,
        value: "zzz".to_string(),
        is_final: true,
    });
    assert_eq!(value(&app, select), "b");
}

#[test]
fn clicking_a_row_proposes_it_and_closes() {
    let mut app = app();
    let (_, button) = spawn_select(&mut app);
    click_button(&mut app, button);
    let a = row(&mut app, "a");
    // The row is pressed, then clicked: the list box reads the click.
    app.world_mut().entity_mut(a).insert(Pressed);
    app.world_mut().trigger(PointerClick {
        entity: a,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit(),
        count: 1,
        duration: Duration::ZERO,
    });
    step(&mut app, 2);
    assert_eq!(proposed(&app), vec!["a".to_string()]);
    assert!(!is_open(&mut app));
}

#[test]
fn choosing_the_current_value_closes_without_a_proposal() {
    let mut app = app();
    let (_, button) = spawn_select(&mut app);
    click_button(&mut app, button);
    let list = list_box(&mut app);
    key(&mut app, list, KeyCode::Enter, Key::Enter);
    assert!(proposed(&app).is_empty());
    assert!(!is_open(&mut app));
}

#[test]
fn escape_closes_without_a_proposal() {
    let mut app = app();
    let (_, button) = spawn_select(&mut app);
    click_button(&mut app, button);
    let list = list_box(&mut app);
    key(&mut app, list, KeyCode::Escape, Key::Escape);
    assert!(!is_open(&mut app));
    assert!(proposed(&app).is_empty());
    assert_eq!(
        app.world()
            .resource::<bevy::input_focus::InputFocus>()
            .get(),
        Some(button)
    );
}

#[test]
fn focus_leaving_closes_it() {
    let mut app = app();
    let (_, button) = spawn_select(&mut app);
    click_button(&mut app, button);
    let outside = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .resource_mut::<bevy::input_focus::InputFocus>()
        .set(outside, FocusCause::Navigated);
    step(&mut app, 2);
    assert!(!is_open(&mut app));
}

#[test]
fn a_press_outside_closes_it_whatever_the_button() {
    let mut app = app();
    let (_, button) = spawn_select(&mut app);
    click_button(&mut app, button);
    let outside = app.world_mut().spawn(Node::default()).id();
    app.world_mut().trigger(PointerPress {
        entity: outside,
        pointer: pointer(),
        button: PointerButton::Secondary,
        hit: hit(),
        count: 1,
    });
    step(&mut app, 2);
    assert!(!is_open(&mut app));
}

#[test]
fn a_press_inside_the_popup_does_not_close_it() {
    let mut app = app();
    let (_, button) = spawn_select(&mut app);
    click_button(&mut app, button);
    let a = row(&mut app, "a");
    app.world_mut().trigger(PointerPress {
        entity: a,
        pointer: pointer(),
        button: PointerButton::Secondary,
        hit: hit(),
        count: 1,
    });
    step(&mut app, 2);
    assert!(is_open(&mut app));
}

#[test]
fn it_is_a_combobox_with_a_listbox_popup_and_option_rows() {
    let mut app = app();
    let (_, button) = spawn_select(&mut app);
    let node = |app: &App, e| app.world().get::<AccessibilityNode>(e).unwrap().0.clone();

    let closed = node(&app, button);
    assert_eq!(closed.role(), Role::ComboBox);
    assert_eq!(closed.has_popup(), Some(HasPopup::Listbox));
    assert_eq!(closed.is_expanded(), Some(false));
    assert_eq!(closed.value(), Some("B"), "the current option's label");

    click_button(&mut app, button);
    assert_eq!(node(&app, button).is_expanded(), Some(true));
    let list = list_box(&mut app);
    assert_eq!(node(&app, list).role(), Role::ListBox);
    let (a, b) = (row(&mut app, "a"), row(&mut app, "b"));
    let b = node(&app, b);
    assert_eq!(b.role(), Role::ListBoxOption);
    assert_eq!(b.label(), Some("B"));
    assert_eq!(b.is_selected(), Some(true));
    assert_eq!(node(&app, a).is_selected(), Some(false));

    click_button(&mut app, button);
    assert_eq!(node(&app, button).is_expanded(), Some(false));
}

#[test]
fn the_accessible_value_follows_the_select_value() {
    let mut app = app();
    let (select, button) = spawn_select(&mut app);
    app.world_mut().get_mut::<SelectValue>(select).unwrap().0 = "c".into();
    step(&mut app, 2);
    let node = &app.world().get::<AccessibilityNode>(button).unwrap().0;
    assert_eq!(node.value(), Some("C"));
}

#[test]
fn a_disabled_button_does_not_open() {
    let mut app = app();
    let (_, button) = spawn_select(&mut app);
    app.world_mut()
        .entity_mut(button)
        .insert(bevy::ui::InteractionDisabled);
    click_button(&mut app, button);
    assert!(!is_open(&mut app));
}
