//! Run with no theme plugin: behaviour alone. The rows come from a stand-in
//! for the styled layer.

use std::time::Duration;

use bevy::camera::NormalizedRenderTarget;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::tab_navigation::NavAction;
use bevy::input_focus::{FocusedInput, InputFocusPlugin};
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::time::TimeUpdateStrategy;
use bevy::ui_widgets::{Activate, ButtonPlugin, MenuPlugin};

use super::*;
use crate::menu::{MenuItemActivated, TemperaMenuItem, insert_item_behavior};

#[derive(Resource, Default)]
struct Activated(Vec<String>);

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::input::InputPlugin)
        .add_plugins((InputFocusPlugin, MenuPlugin, ButtonPlugin))
        .add_plugins(crate::TemperaWidgetsPlugin)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            50,
        )))
        .init_resource::<Activated>()
        .add_systems(
            Update,
            |mut r: MessageReader<MenuItemActivated>, mut log: ResMut<Activated>| {
                log.0.extend(r.read().map(|m| m.id.clone()));
            },
        )
        .add_observer(dress);
    app.update();
    app
}

fn dress(on: On<DropdownPopupOpened>, mut commands: Commands) {
    for (i, spec) in on.items.iter().enumerate() {
        let mut row = commands.spawn((
            Node::default(),
            InheritedVisibility::VISIBLE,
            ChildOf(on.popup),
        ));
        insert_item_behavior(&mut row, spec, i as i32);
    }
}

fn spawn_dropdown(app: &mut App) -> (Entity, Entity) {
    let root = app
        .world_mut()
        .spawn((
            Dropdown,
            DropdownItems(vec![
                MenuItemSpec::new("new").label("New"),
                MenuItemSpec::new("open").label("Open"),
            ]),
            Node::default(),
        ))
        .id();
    let button = app
        .world_mut()
        .spawn((DropdownButton, Node::default(), ChildOf(root)))
        .id();
    app.update();
    (root, button)
}

fn step(app: &mut App, n: usize) {
    for _ in 0..n {
        app.update();
    }
}

fn is_open(app: &mut App) -> bool {
    app.world_mut()
        .query_filtered::<(), With<DropdownPopup>>()
        .iter(app.world())
        .count()
        == 1
}

fn toggle(app: &mut App, button: Entity) {
    app.world_mut().trigger(Activate { entity: button });
    step(app, 3);
}

fn row(app: &mut App, id: &str) -> Entity {
    app.world_mut()
        .query::<(Entity, &TemperaMenuItem)>()
        .iter(app.world())
        .find(|(_, i)| i.id == id)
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

#[test]
fn the_button_opens_a_menu_popup_under_the_root() {
    let mut app = app();
    let (root, button) = spawn_dropdown(&mut app);
    toggle(&mut app, button);
    assert!(is_open(&mut app));
    let popup = app
        .world_mut()
        .query_filtered::<Entity, With<DropdownPopup>>()
        .single(app.world())
        .unwrap();
    assert_eq!(app.world().get::<ChildOf>(popup).unwrap().parent(), root);
    assert!(app.world().get::<MenuPopup>(popup).is_some());
    assert!(app.world().get::<OverrideClip>(popup).is_some());
    assert!(app.world().get::<GlobalZIndex>(popup).is_some());
    let popover = app.world().get::<Popover>(popup).unwrap();
    assert_eq!(popover.positions[0].side, PopoverSide::Bottom);
    assert!(popover.positions.iter().any(|p| p.side == PopoverSide::Top));
    assert_eq!(
        *app.world().get::<MenuFocusState>(popup).unwrap(),
        MenuFocusState::Open
    );
    row(&mut app, "new");
    row(&mut app, "open");
}

fn open_from_keyboard(app: &mut App, button: Entity, nav: NavAction) {
    app.world_mut().trigger(MenuEvent {
        action: MenuAction::Open(nav),
        source: button,
    });
    step(app, 4);
}

#[test]
fn opening_from_the_keyboard_focuses_the_first_or_last_row() {
    for (nav, id) in [(NavAction::First, "new"), (NavAction::Last, "open")] {
        let mut app = app();
        let (_, button) = spawn_dropdown(&mut app);
        open_from_keyboard(&mut app, button, nav);
        assert!(is_open(&mut app));
        let want = row(&mut app, id);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(want),
            "{nav:?} left the focus off the `{id}` row"
        );
    }
}

#[test]
fn the_button_toggles() {
    let mut app = app();
    let (_, button) = spawn_dropdown(&mut app);
    toggle(&mut app, button);
    toggle(&mut app, button);
    assert!(!is_open(&mut app));
}

#[test]
fn activating_a_row_reports_it_and_closes() {
    let mut app = app();
    let (_, button) = spawn_dropdown(&mut app);
    toggle(&mut app, button);
    let open = row(&mut app, "open");
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(open, FocusCause::Navigated);
    app.update();
    key(&mut app, open, KeyCode::Enter, Key::Enter);
    assert_eq!(app.world().resource::<Activated>().0, vec!["open"]);
    assert!(!is_open(&mut app));
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(button));
}

#[test]
fn escape_closes_it_without_activating() {
    let mut app = app();
    let (_, button) = spawn_dropdown(&mut app);
    toggle(&mut app, button);
    let popup = app
        .world_mut()
        .query_filtered::<Entity, With<DropdownPopup>>()
        .single(app.world())
        .unwrap();
    key(&mut app, popup, KeyCode::Escape, Key::Escape);
    assert!(!is_open(&mut app));
    assert!(app.world().resource::<Activated>().0.is_empty());
}

#[test]
fn focus_leaving_closes_it() {
    let mut app = app();
    let (_, button) = spawn_dropdown(&mut app);
    toggle(&mut app, button);
    let outside = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(outside, FocusCause::Navigated);
    step(&mut app, 2);
    assert!(!is_open(&mut app));
}

fn press(app: &mut App, entity: Entity, button: PointerButton) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 800,
                    height: 600,
                },
                position: Vec2::ZERO,
            },
        ),
        button,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        count: 1,
    });
    step(app, 2);
}

#[test]
fn a_press_outside_closes_it_and_one_inside_does_not() {
    let mut app = app();
    let (_, button) = spawn_dropdown(&mut app);
    toggle(&mut app, button);
    let inside = row(&mut app, "new");
    press(&mut app, inside, PointerButton::Secondary);
    assert!(is_open(&mut app));
    let outside = app.world_mut().spawn(Node::default()).id();
    press(&mut app, outside, PointerButton::Secondary);
    assert!(!is_open(&mut app));
}

#[test]
fn the_trigger_says_it_has_a_menu_and_follows_its_expansion() {
    let mut app = app();
    let (_, button) = spawn_dropdown(&mut app);
    let node = |app: &App| {
        app.world()
            .get::<AccessibilityNode>(button)
            .unwrap()
            .0
            .clone()
    };
    assert_eq!(node(&app).role(), Role::Button);
    assert_eq!(node(&app).has_popup(), Some(HasPopup::Menu));
    assert_eq!(node(&app).is_expanded(), Some(false));
    toggle(&mut app, button);
    assert_eq!(node(&app).is_expanded(), Some(true));
    toggle(&mut app, button);
    assert_eq!(node(&app).is_expanded(), Some(false));
}
