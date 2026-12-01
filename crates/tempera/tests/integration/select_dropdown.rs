//! Where a select's popup and a dropdown's menu land, with a real layout pass.
//!
//! Both are `Popover` children of the control that opened them, so they are
//! placed against its box, flip above it at the render target's edge, and are
//! not cut off by a clipping ancestor. The render target is 1000x1000.

use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::system::SystemState;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerPress, PointerRelease};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::{CalculatedClip, ComputedNode, OverrideClip, UiGlobalTransform};
use bevy::ui_widgets::{ActiveDescendant, ButtonPlugin, ListBoxPlugin, ValueChange};
use tempera::context_menu::{MenuItemActivated, MenuItemSpec, TemperaMenuItem};
use tempera::dropdown_menu::{
    DropdownButton, DropdownMenuPlugin, DropdownPopup, DropdownStyle, spawn_dropdown,
};
use tempera::select::{
    OptionId, Select, SelectButton, SelectListBox, SelectOption, SelectPlugin, SelectPopup,
    SelectStyle, SelectValue, select_self_update, spawn_select,
};

use super::context_menu_placement::menu_app;

fn app() -> App {
    let mut app = menu_app();
    app.add_plugins((
        ButtonPlugin,
        ListBoxPlugin,
        DropdownMenuPlugin,
        SelectPlugin,
    ));
    app.init_resource::<Activated>().add_systems(
        Update,
        |mut r: MessageReader<MenuItemActivated>, mut log: ResMut<Activated>| {
            log.0.extend(r.read().map(|m| m.id.clone()));
        },
    );
    app.init_resource::<Proposed>().add_observer(
        |on: On<ValueChange<String>>, mut proposed: ResMut<Proposed>| {
            proposed.0.push(on.value.clone());
        },
    );
    app.update();
    app
}

#[derive(Resource, Default)]
struct Activated(Vec<String>);

#[derive(Resource, Default)]
struct Proposed(Vec<String>);

fn options() -> Vec<SelectOption> {
    ["a", "b", "c"]
        .into_iter()
        .map(|id| SelectOption {
            id: id.into(),
            label: id.to_uppercase(),
        })
        .collect()
}

/// A select showing `b`, absolutely placed with its top-left at `(x, y)`.
/// Returns (select, button).
fn select_at(app: &mut App, x: f32, y: f32) -> (Entity, Entity) {
    let world = app.world_mut();
    let mut state: SystemState<(Commands, SelectStyle)> = SystemState::new(world);
    let select = {
        let (mut commands, style) = state.get(world).expect("theme resources present");
        spawn_select(&mut commands, &style, options(), "b")
    };
    state.apply(world);
    place(app, select, x, y);
    let button = button_of(app, select);
    (select, button)
}

fn place(app: &mut App, entity: Entity, x: f32, y: f32) {
    let mut node = app.world_mut().get_mut::<Node>(entity).unwrap();
    node.position_type = PositionType::Absolute;
    node.left = Val::Px(x);
    node.top = Val::Px(y);
    app.update();
}

fn button_of(app: &mut App, select: Entity) -> Entity {
    let children = app.world().get::<Children>(select).unwrap();
    children
        .iter()
        .find(|c| app.world().get::<SelectButton>(*c).is_some())
        .expect("the select has a button")
}

fn pointer() -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1000,
                height: 1000,
            },
            position: Vec2::ZERO,
        },
    )
}

fn press(app: &mut App, entity: Entity, button: PointerButton) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer(),
        button,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        count: 1,
    });
    for _ in 0..3 {
        app.update();
    }
}

/// A primary click on a button: press, then release, so it can be pressed again.
fn click(app: &mut App, entity: Entity) {
    press(app, entity, PointerButton::Primary);
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.update();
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
    for _ in 0..3 {
        app.update();
    }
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

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.5
}

fn popup(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<SelectPopup>>()
        .single(app.world())
        .expect("an open select")
}

fn is_open(app: &mut App) -> bool {
    app.world_mut()
        .query_filtered::<(), With<SelectPopup>>()
        .iter(app.world())
        .count()
        == 1
}

fn list_box(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<SelectListBox>>()
        .single(app.world())
        .expect("an open select")
}

fn option_row(app: &mut App, id: &str) -> Entity {
    app.world_mut()
        .query::<(Entity, &OptionId)>()
        .iter(app.world())
        .find(|(_, o)| o.0 == id)
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("no option `{id}`"))
}

fn value(app: &App, select: Entity) -> String {
    app.world().get::<SelectValue>(select).unwrap().0.clone()
}

// ---------------------------------------------------------------------------
// Select
// ---------------------------------------------------------------------------

#[test]
fn clicking_the_select_opens_a_popup_of_its_options() {
    let mut app = app();
    let (_, button) = select_at(&mut app, 200.0, 300.0);
    assert!(!is_open(&mut app));
    click(&mut app, button);
    assert!(is_open(&mut app));
    for id in ["a", "b", "c"] {
        option_row(&mut app, id);
    }
    let b = option_row(&mut app, "b");
    assert!(
        app.world().get::<bevy::ui::Selected>(b).is_some(),
        "the current value is the selected row"
    );
}

#[test]
fn an_arrow_key_and_enter_pick_and_emit_the_option_id() {
    let mut app = app();
    let (select, button) = select_at(&mut app, 200.0, 300.0);
    click(&mut app, button);
    let list = list_box(&mut app);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(list),
        "the focus is in the popup, so arrow keys reach the list box"
    );

    key(&mut app, list, KeyCode::ArrowDown, Key::ArrowDown);
    key(&mut app, list, KeyCode::Enter, Key::Enter);

    assert_eq!(app.world().resource::<Proposed>().0, vec!["c".to_string()]);
    assert!(!is_open(&mut app));
    assert_eq!(value(&app, select), "b", "the select proposed, not applied");
}

#[test]
fn with_self_update_the_pick_changes_the_value_and_the_display() {
    let mut app = app();
    app.add_observer(select_self_update);
    let (select, button) = select_at(&mut app, 200.0, 300.0);
    click(&mut app, button);
    let list = list_box(&mut app);
    key(&mut app, list, KeyCode::ArrowUp, Key::ArrowUp);
    key(&mut app, list, KeyCode::Enter, Key::Enter);

    assert_eq!(value(&app, select), "a");
    let shown: Vec<String> = app
        .world_mut()
        .query_filtered::<&Text, With<tempera::select::SelectDisplayText>>()
        .iter(app.world())
        .map(|t| t.0.clone())
        .collect();
    assert_eq!(shown, vec!["A".to_string()]);
}

#[test]
fn reopening_highlights_the_current_value() {
    let mut app = app();
    app.add_observer(select_self_update);
    let (_, button) = select_at(&mut app, 200.0, 300.0);
    click(&mut app, button);
    let list = list_box(&mut app);
    key(&mut app, list, KeyCode::ArrowDown, Key::ArrowDown);
    key(&mut app, list, KeyCode::Enter, Key::Enter);

    click(&mut app, button);
    let list = list_box(&mut app);
    let c = option_row(&mut app, "c");
    assert_eq!(
        app.world().get::<ActiveDescendant>(list).unwrap().0,
        Some(c),
        "the keyboard starts on the current value"
    );
    let bg = app.world().get::<BackgroundColor>(c).unwrap().0;
    assert_ne!(bg, Color::NONE, "and it is painted");
}

#[test]
fn escape_closes_it() {
    let mut app = app();
    let (_, button) = select_at(&mut app, 200.0, 300.0);
    click(&mut app, button);
    let list = list_box(&mut app);
    key(&mut app, list, KeyCode::Escape, Key::Escape);
    assert!(!is_open(&mut app));
    assert!(app.world().resource::<Proposed>().0.is_empty());
}

#[test]
fn it_opens_below_the_select_at_least_as_wide() {
    let mut app = app();
    let (select, button) = select_at(&mut app, 200.0, 300.0);
    click(&mut app, button);
    let popup = popup(&mut app);
    let (s_min, s_max) = rect(&app, select);
    let (p_min, p_max) = rect(&app, popup);
    assert!(p_min.y >= s_max.y, "below: {p_min:?} vs {s_max:?}");
    assert!(near(p_min.y, s_max.y + 2.0), "just below: {p_min:?}");
    assert!(near(p_min.x, s_min.x), "aligned to its start: {p_min:?}");
    assert!(p_max.x - p_min.x >= s_max.x - s_min.x - 1.0, "as wide");
}

#[test]
fn it_flips_above_at_the_bottom_edge() {
    let mut app = app();
    let (select, button) = select_at(&mut app, 200.0, 970.0);
    click(&mut app, button);
    let popup = popup(&mut app);
    let (s_min, _) = rect(&app, select);
    let (p_min, p_max) = rect(&app, popup);
    assert!(near(p_max.y, s_min.y - 2.0), "above the select: {p_max:?}");
    assert!(p_min.y >= 0.0);
}

#[test]
fn a_clipping_ancestor_does_not_clip_it() {
    let mut app = app();
    let (select, button) = select_at(&mut app, 0.0, 0.0);
    // A small clipping box that holds the select, as a toolbar or a scroll
    // area would.
    let clipper = app
        .world_mut()
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(200.0),
            top: Val::Px(300.0),
            width: Val::Px(130.0),
            height: Val::Px(30.0),
            overflow: Overflow::clip(),
            ..default()
        })
        .id();
    app.world_mut().entity_mut(select).insert(ChildOf(clipper));
    app.world_mut()
        .get_mut::<Node>(select)
        .unwrap()
        .position_type = PositionType::Relative;
    app.update();

    click(&mut app, button);
    let popup = popup(&mut app);
    assert!(app.world().get::<OverrideClip>(popup).is_some());
    assert!(
        app.world().get::<CalculatedClip>(popup).is_none(),
        "the popup was cut off by a clipping ancestor of the select"
    );
    let (p_min, p_max) = rect(&app, popup);
    assert!(
        p_max.y - p_min.y > 30.0,
        "taller than the clipper: {p_min:?}..{p_max:?}"
    );
}

#[test]
fn the_select_is_on_the_render_target_it_is_spawned_on() {
    // No `PrimaryWindow` exists in this app: placement reads nothing global.
    let mut app = app();
    let (_, button) = select_at(&mut app, 200.0, 300.0);
    click(&mut app, button);
    assert!(is_open(&mut app));
    assert!(
        app.world_mut()
            .query_filtered::<(), With<bevy::window::PrimaryWindow>>()
            .iter(app.world())
            .next()
            .is_none()
    );
}

#[test]
fn a_right_click_outside_closes_it() {
    let mut app = app();
    let (_, button) = select_at(&mut app, 200.0, 300.0);
    click(&mut app, button);
    let outside = app.world_mut().spawn(Node::default()).id();
    press(&mut app, outside, PointerButton::Secondary);
    assert!(!is_open(&mut app));
}

#[test]
fn a_select_is_still_a_select() {
    let mut app = app();
    let (select, _) = select_at(&mut app, 200.0, 300.0);
    assert!(app.world().get::<Select>(select).is_some());
}

// ---------------------------------------------------------------------------
// Dropdown
// ---------------------------------------------------------------------------

fn dropdown_at(app: &mut App, x: f32, y: f32) -> Entity {
    let world = app.world_mut();
    let mut state: SystemState<(Commands, DropdownStyle)> = SystemState::new(world);
    let trigger = {
        let (mut commands, style) = state.get(world).expect("theme resources present");
        spawn_dropdown(
            &mut commands,
            &style,
            "File",
            vec![
                MenuItemSpec::new("new").label("New"),
                MenuItemSpec::new("open").label("Open"),
            ],
        )
    };
    state.apply(world);
    place(app, trigger, x, y);
    trigger
}

fn button_of_dropdown(app: &mut App, root: Entity) -> Entity {
    let children = app.world().get::<Children>(root).unwrap();
    children
        .iter()
        .find(|c| app.world().get::<DropdownButton>(*c).is_some())
        .expect("the dropdown has a button")
}

fn menu_popup(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<DropdownPopup>>()
        .single(app.world())
        .expect("an open dropdown")
}

fn open_dropdown(app: &mut App, root: Entity) {
    let button = button_of_dropdown(app, root);
    click(app, button);
}

#[test]
fn the_dropdown_opens_below_its_trigger() {
    let mut app = app();
    let root = dropdown_at(&mut app, 200.0, 300.0);
    open_dropdown(&mut app, root);
    let popup = menu_popup(&mut app);
    let button = button_of_dropdown(&mut app, root);
    let (t_min, t_max) = rect(&app, button);
    let (p_min, p_max) = rect(&app, popup);
    assert!(
        near(p_min.y, t_max.y + 4.0),
        "below: {p_min:?} vs {t_max:?}"
    );
    assert!(near(p_min.x, t_min.x), "aligned to its start: {p_min:?}");
    assert!(p_max.y > p_min.y);
    assert_eq!(app.world().get::<ChildOf>(popup).unwrap().parent(), root);
}

#[test]
fn the_dropdown_flips_above_at_the_bottom_edge() {
    let mut app = app();
    let root = dropdown_at(&mut app, 200.0, 975.0);
    open_dropdown(&mut app, root);
    let popup = menu_popup(&mut app);
    let button = button_of_dropdown(&mut app, root);
    let (t_min, _) = rect(&app, button);
    let (p_min, p_max) = rect(&app, popup);
    assert!(
        near(p_max.y, t_min.y - 4.0),
        "above: {p_max:?} vs {t_min:?}"
    );
    assert!(p_min.y >= 0.0);
}

#[test]
fn a_clipping_ancestor_does_not_clip_the_dropdown() {
    let mut app = app();
    let root = dropdown_at(&mut app, 0.0, 0.0);
    let clipper = app
        .world_mut()
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(200.0),
            top: Val::Px(300.0),
            width: Val::Px(80.0),
            height: Val::Px(40.0),
            overflow: Overflow::clip(),
            ..default()
        })
        .id();
    app.world_mut().entity_mut(root).insert(ChildOf(clipper));
    app.world_mut().get_mut::<Node>(root).unwrap().position_type = PositionType::Relative;
    app.update();
    open_dropdown(&mut app, root);
    let popup = menu_popup(&mut app);
    assert!(app.world().get::<CalculatedClip>(popup).is_none());
}

#[test]
fn activating_an_item_emits_it_and_closes_the_menu() {
    let mut app = app();
    let root = dropdown_at(&mut app, 200.0, 300.0);
    open_dropdown(&mut app, root);
    let open = app
        .world_mut()
        .query::<(Entity, &TemperaMenuItem)>()
        .iter(app.world())
        .find(|(_, i)| i.id == "open")
        .map(|(e, _)| e)
        .unwrap();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(open, FocusCause::Navigated);
    app.update();
    key(&mut app, open, KeyCode::Enter, Key::Enter);

    assert_eq!(
        app.world().resource::<Activated>().0,
        vec!["open".to_string()]
    );
    assert_eq!(
        app.world_mut()
            .query_filtered::<(), With<DropdownPopup>>()
            .iter(app.world())
            .count(),
        0,
        "the menu closed"
    );
}
