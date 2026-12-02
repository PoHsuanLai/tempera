//! Run with no theme plugin: behaviour alone.
//!
//! The rows come from a stand-in for the styled layer: an observer that turns
//! [`MenuLevelOpened`] into bare rows with [`insert_item_behavior`].

use std::time::Duration;

use accesskit::Role;
use bevy::camera::NormalizedRenderTarget;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus, InputFocusPlugin};
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::time::TimeUpdateStrategy;
use bevy::ui::Pressed;
use bevy::ui_widgets::MenuPlugin;

use super::*;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::input::InputPlugin)
        .add_plugins((InputFocusPlugin, MenuPlugin))
        .add_plugins(crate::TemperaWidgetsPlugin)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            50,
        )))
        .init_resource::<Reports>()
        .add_observer(|on: On<MenuItemActivated>, mut r: ResMut<Reports>| {
            r.activated.push(on.id.clone());
        })
        .add_observer(|_: On<MenuClosed>, mut r: ResMut<Reports>| r.closed += 1)
        .add_observer(dress);
    app.update();
    app
}

/// What the events reported, in order.
#[derive(Resource, Default)]
struct Reports {
    activated: Vec<String>,
    closed: usize,
}

/// What the styled layer does, minus the styling.
fn dress(on: On<MenuLevelOpened>, mut commands: Commands) {
    let mut tab = 0;
    for spec in &on.items {
        // No visibility plugin here, so say what it would: tab navigation skips
        // rows that are not inherited-visible.
        let mut row = commands.spawn((
            Node::default(),
            InheritedVisibility::VISIBLE,
            ChildOf(on.popup),
        ));
        insert_item_behavior(&mut row, spec, tab);
        if spec.enabled {
            tab += 1;
        }
    }
}

fn items() -> Vec<MenuItemSpec> {
    vec![
        MenuItemSpec::new("a").label("A"),
        MenuItemSpec::new("more").label("More").children(vec![
            MenuItemSpec::new("deep").label("Deep"),
            MenuItemSpec::new("deeper")
                .label("Deeper")
                .children(vec![MenuItemSpec::new("deepest")]),
        ]),
        MenuItemSpec::new("b").label("B"),
    ]
}

fn open(app: &mut App) {
    app.world_mut()
        .write_message(OpenContextMenu(MenuRequest::new(
            Vec2::new(10.0, 10.0),
            items(),
        )));
    app.update();
    app.update();
}

fn count<C: Component>(app: &mut App) -> usize {
    app.world_mut()
        .query_filtered::<(), With<C>>()
        .iter(app.world())
        .count()
}

fn root(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<MenuRootMarker>>()
        .single(app.world())
        .expect("one open menu")
}

fn row(app: &mut App, id: &str) -> Entity {
    app.world_mut()
        .query::<(Entity, &TemperaMenuItem)>()
        .iter(app.world())
        .find(|(_, item)| item.id == id)
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("no row `{id}`"))
}

fn submenu_of(app: &App, item: Entity) -> Option<Entity> {
    app.world()
        .get::<OpenSubMenu>(item)
        .and_then(OpenSubMenu::popup)
}

fn hover(app: &mut App, entity: Entity, hovered: bool) {
    app.world_mut().entity_mut(entity).insert(Hovered(hovered));
}

fn step(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn is_open(app: &mut App) -> bool {
    count::<MenuAnchor>(app) == 1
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

fn press(app: &mut App, entity: Entity, button: PointerButton) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer(),
        button,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        count: 1,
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
    step(app, 2);
}

fn focus(app: &mut App, entity: Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
    app.update();
}

/// Open the menu and the `more` submenu; returns (root, more, submenu).
fn open_with_submenu(app: &mut App) -> (Entity, Entity, Entity) {
    open(app);
    let more = row(app, "more");
    hover(app, more, true);
    step(app, 5);
    let sub = submenu_of(app, more).expect("hover opened the submenu");
    (root(app), more, sub)
}

#[test]
fn a_request_spawns_a_zero_size_anchor_with_a_popover_popup() {
    let mut app = app();
    open(&mut app);

    let popup = root(&mut app);
    let world = app.world();
    let anchor = world.get::<ChildOf>(popup).expect("popup has a parent").0;
    assert!(world.get::<MenuAnchor>(anchor).is_some());
    let node = world.get::<Node>(anchor).unwrap();
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!((node.left, node.top), (Val::Px(10.0), Val::Px(10.0)));
    assert_eq!((node.width, node.height), (Val::Px(0.0), Val::Px(0.0)));
    assert!(
        world.get::<ChildOf>(anchor).is_none(),
        "the anchor is a UI root, not a child of some window node"
    );

    let popover = world.get::<Popover>(popup).expect("placement is Popover");
    let sides: Vec<_> = popover
        .positions
        .iter()
        .map(|p| (p.side, p.align))
        .collect();
    assert_eq!(
        sides,
        vec![
            (PopoverSide::Bottom, PopoverAlign::Start),
            (PopoverSide::Bottom, PopoverAlign::End),
            (PopoverSide::Top, PopoverAlign::Start),
            (PopoverSide::Top, PopoverAlign::End),
        ]
    );
    assert_eq!(popover.window_margin, MENU_WINDOW_MARGIN);
    assert!(world.get::<OverrideClip>(popup).is_some());
    assert_eq!(world.get::<GlobalZIndex>(popup).unwrap().0, MENU_Z_INDEX);
    assert_eq!(
        world.get::<SubmenuTimings>(popup),
        Some(&SubmenuTimings::default())
    );
}

#[test]
fn a_request_for_a_camera_targets_its_render_target() {
    let mut app = app();
    let camera = app.world_mut().spawn_empty().id();
    app.world_mut().write_message(OpenContextMenu(
        MenuRequest::new(Vec2::ZERO, items()).on_camera(camera),
    ));
    app.update();
    let anchor = app
        .world_mut()
        .query_filtered::<&UiTargetCamera, With<MenuAnchor>>()
        .single(app.world())
        .expect("the anchor targets a camera");
    assert_eq!(anchor.0, camera);
}

#[test]
fn a_new_request_replaces_the_open_menu() {
    let mut app = app();
    open(&mut app);
    open(&mut app);
    assert_eq!(count::<MenuAnchor>(&mut app), 1);
    assert_eq!(count::<MenuRootMarker>(&mut app), 1);
}

#[test]
fn hovering_a_submenu_row_opens_it_after_the_delay() {
    let mut app = app();
    open(&mut app);
    let more = row(&mut app, "more");

    hover(&mut app, more, true);
    step(&mut app, 2);
    assert!(
        submenu_of(&app, more).is_none(),
        "opened before the 100ms delay"
    );
    step(&mut app, 3);
    let sub = submenu_of(&app, more).expect("the delay has passed");
    assert_eq!(app.world().get::<SubMenuOf>(sub).unwrap().0, more);
    assert_eq!(
        app.world().get::<ChildOf>(sub).unwrap().0,
        more,
        "the submenu is a child of its row, so Popover places it against the row"
    );
    assert_eq!(
        count::<TemperaMenuItem>(&mut app),
        5,
        "root rows a, more, b plus the submenu's two"
    );
}

#[test]
fn a_submenu_is_a_popover_to_the_right_falling_back_to_the_left() {
    let mut app = app();
    let (_, _, sub) = open_with_submenu(&mut app);

    let popover = app.world().get::<Popover>(sub).unwrap();
    assert_eq!(
        (popover.positions[0].side, popover.positions[0].align),
        (PopoverSide::Right, PopoverAlign::Start)
    );
    assert_eq!(popover.positions[1].side, PopoverSide::Left);
    assert!(app.world().get::<OverrideClip>(sub).is_some());
    assert_eq!(
        app.world().get::<GlobalZIndex>(sub).unwrap().0,
        MENU_Z_INDEX + 1
    );
}

#[test]
fn leaving_before_the_delay_cancels_the_open() {
    let mut app = app();
    open(&mut app);
    let more = row(&mut app, "more");

    hover(&mut app, more, true);
    step(&mut app, 1);
    hover(&mut app, more, false);
    step(&mut app, 6);
    assert!(submenu_of(&app, more).is_none());
}

#[test]
fn a_submenu_closes_after_the_close_delay() {
    let mut app = app();
    let (_, more, _) = open_with_submenu(&mut app);

    hover(&mut app, more, false);
    step(&mut app, 2);
    assert!(
        submenu_of(&app, more).is_some(),
        "closed before the 150ms delay"
    );
    step(&mut app, 4);
    assert!(submenu_of(&app, more).is_none(), "the delay has passed");
    assert!(is_open(&mut app), "only the submenu closed");
}

#[test]
fn coming_back_within_the_delay_keeps_the_submenu() {
    let mut app = app();
    let (_, more, sub) = open_with_submenu(&mut app);

    hover(&mut app, more, false);
    step(&mut app, 2);
    // Hovered on a row also covers its submenu, so entering the submenu looks
    // like this.
    hover(&mut app, more, true);
    step(&mut app, 8);
    assert_eq!(submenu_of(&app, more), Some(sub));
}

#[test]
fn timings_are_data_on_the_root() {
    let mut app = app();
    open(&mut app);
    let popup = root(&mut app);
    app.world_mut().entity_mut(popup).insert(SubmenuTimings {
        open: Duration::ZERO,
        close: Duration::from_secs(10),
    });
    let more = row(&mut app, "more");

    hover(&mut app, more, true);
    step(&mut app, 2);
    assert!(submenu_of(&app, more).is_some(), "no open delay");
    hover(&mut app, more, false);
    step(&mut app, 20);
    assert!(submenu_of(&app, more).is_some(), "ten second close delay");
}

#[test]
fn moving_to_another_row_closes_the_submenu_at_once() {
    let mut app = app();
    let (_, more, _) = open_with_submenu(&mut app);
    let b = row(&mut app, "b");

    hover(&mut app, more, false);
    hover(&mut app, b, true);
    step(&mut app, 2);
    assert!(submenu_of(&app, more).is_none());
}

#[test]
fn clicking_a_disabled_submenu_row_opens_no_submenu() {
    let mut app = app();
    app.world_mut()
        .write_message(OpenContextMenu(MenuRequest::new(
            Vec2::ZERO,
            vec![
                MenuItemSpec::new("more")
                    .disabled()
                    .children(vec![MenuItemSpec::new("deep")]),
                MenuItemSpec::new("b"),
            ],
        )));
    step(&mut app, 2);
    let more = row(&mut app, "more");
    app.world_mut().trigger(PointerClick {
        entity: more,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: Duration::ZERO,
        count: 1,
    });
    // Not hovered, so an open submenu would close again after the close delay:
    // look right after the click, not at the end.
    step(&mut app, 2);
    assert!(is_open(&mut app), "the menu itself must survive the click");
    assert!(submenu_of(&app, more).is_none(), "a click opened it");
}

#[test]
fn a_disabled_row_does_not_open_its_submenu() {
    let mut app = app();
    app.world_mut()
        .write_message(OpenContextMenu(MenuRequest::new(
            Vec2::ZERO,
            vec![
                MenuItemSpec::new("more")
                    .disabled()
                    .children(vec![MenuItemSpec::new("deep")]),
            ],
        )));
    step(&mut app, 2);
    let more = row(&mut app, "more");
    hover(&mut app, more, true);
    step(&mut app, 6);
    assert!(submenu_of(&app, more).is_none());
}

#[test]
fn submenus_nest() {
    let mut app = app();
    let (_, _, sub) = open_with_submenu(&mut app);
    let deeper = row(&mut app, "deeper");
    hover(&mut app, deeper, true);
    step(&mut app, 5);
    let subsub = submenu_of(&app, deeper).expect("a submenu of a submenu");
    assert_eq!(
        app.world().get::<GlobalZIndex>(subsub).unwrap().0,
        MENU_Z_INDEX + 2
    );
    assert_eq!(app.world().get::<ChildOf>(deeper).unwrap().0, sub);
}

#[test]
fn activating_a_submenu_item_closes_the_whole_tree() {
    let mut app = app();
    let (_, _, _) = open_with_submenu(&mut app);
    let deep = row(&mut app, "deep");

    // What a click does in Bevy: the press marks the row, the click activates
    // it and sends `CloseAll` up the tree.
    app.world_mut().entity_mut(deep).insert(Pressed);
    app.world_mut().trigger(PointerClick {
        entity: deep,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: Duration::ZERO,
        count: 1,
    });
    app.update();

    assert!(!is_open(&mut app), "the root survived an activation");
    assert_eq!(count::<MenuRootMarker>(&mut app), 0);
    let reports = app.world().resource::<Reports>();
    assert_eq!(
        reports.activated,
        vec!["deep".to_owned()],
        "reported exactly once"
    );
    assert_eq!(reports.closed, 1);
}

#[test]
fn close_all_from_a_submenu_closes_the_whole_tree() {
    let mut app = app();
    let (_, _, sub) = open_with_submenu(&mut app);

    app.world_mut().trigger(MenuEvent {
        source: sub,
        action: MenuAction::CloseAll,
    });
    app.update();
    assert!(!is_open(&mut app));
    assert_eq!(count::<SubMenuOf>(&mut app), 0);
}

#[test]
fn the_menu_stays_open_while_nothing_happens() {
    // The premise of the focus tests below: Bevy's focus-loss check is live
    // and the freshly opened menu passes it.
    let mut app = app();
    open(&mut app);
    step(&mut app, 5);
    assert!(is_open(&mut app));
    let popup = root(&mut app);
    assert_eq!(
        app.world().get::<MenuFocusState>(popup),
        Some(&MenuFocusState::Open)
    );
}

#[test]
fn focus_leaving_the_menu_still_closes_it() {
    // Bevy's dismissal, unchanged. Without this the next test would pass for
    // the wrong reason.
    let mut app = app();
    open(&mut app);
    let outside = app.world_mut().spawn(Node::default()).id();
    focus(&mut app, outside);
    step(&mut app, 2);
    assert!(!is_open(&mut app));
}

#[test]
fn moving_focus_into_a_submenu_does_not_close_the_parent() {
    let mut app = app();
    let (popup, _, sub) = open_with_submenu(&mut app);
    let deep = row(&mut app, "deep");

    focus(&mut app, deep);
    step(&mut app, 3);

    assert!(
        is_open(&mut app),
        "Bevy closed the parent on focus in a submenu"
    );
    assert_eq!(
        app.world().get::<MenuFocusState>(popup),
        Some(&MenuFocusState::Open)
    );
    assert!(app.world().get_entity(sub).is_ok(), "and the submenu stays");
    assert_eq!(
        app.world().get::<MenuFocusState>(sub),
        Some(&MenuFocusState::Closed),
        "Bevy does not manage a submenu's focus"
    );

    // And back to the parent's own row: not a focus loss either.
    let a = row(&mut app, "a");
    focus(&mut app, a);
    step(&mut app, 3);
    assert!(is_open(&mut app));
    assert!(app.world().get_entity(sub).is_ok());
}

#[test]
fn closing_a_submenu_that_holds_the_focus_moves_it_to_the_row() {
    let mut app = app();
    let (_, more, _) = open_with_submenu(&mut app);
    let deep = row(&mut app, "deep");
    focus(&mut app, deep);

    hover(&mut app, more, false);
    // The focus is inside the submenu, so it counts as in use.
    step(&mut app, 8);
    assert!(submenu_of(&app, more).is_some());

    // Move the focus out of it and let it time out; the tree must survive.
    let b = row(&mut app, "b");
    focus(&mut app, b);
    step(&mut app, 8);
    assert!(submenu_of(&app, more).is_none());
    assert!(is_open(&mut app));
}

#[test]
fn a_forced_close_with_focus_inside_hands_the_focus_to_the_row() {
    let mut app = app();
    let (_, more, sub) = open_with_submenu(&mut app);
    let deep = row(&mut app, "deep");
    focus(&mut app, deep);

    // Arrow left: close and return to the row.
    key(&mut app, sub, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert!(submenu_of(&app, more).is_none());
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(more));
    assert!(is_open(&mut app), "the tree survives leaving a submenu");
}

#[test]
fn arrow_right_opens_a_submenu_and_focuses_its_first_row() {
    let mut app = app();
    open(&mut app);
    let more = row(&mut app, "more");
    focus(&mut app, more);

    key(&mut app, more, KeyCode::ArrowRight, Key::ArrowRight);
    step(&mut app, 3);

    let sub = submenu_of(&app, more).expect("arrow right opened it");
    let deep = row(&mut app, "deep");
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(deep));
    assert!(
        is_open(&mut app),
        "focus into the submenu kept the tree open"
    );
    // Keyboard focus keeps it open with the pointer elsewhere.
    step(&mut app, 10);
    assert_eq!(submenu_of(&app, more), Some(sub));
}

#[test]
fn a_press_outside_closes_the_menu_whatever_the_button() {
    for button in [PointerButton::Primary, PointerButton::Secondary] {
        let mut app = app();
        open(&mut app);
        let outside = app.world_mut().spawn(Node::default()).id();
        press(&mut app, outside, button);
        assert!(!is_open(&mut app), "{button:?} outside left the menu open");
    }
}

#[test]
fn a_press_inside_or_in_a_submenu_does_not_close_it() {
    let mut app = app();
    let (popup, _, _) = open_with_submenu(&mut app);
    let a = row(&mut app, "a");
    let deep = row(&mut app, "deep");
    let deepest_parent = row(&mut app, "deeper");

    for target in [popup, a, deep, deepest_parent] {
        press(&mut app, target, PointerButton::Secondary);
        assert!(is_open(&mut app), "a press inside closed the menu");
    }
}

#[test]
fn a_press_with_no_menu_open_does_nothing() {
    let mut app = app();
    let outside = app.world_mut().spawn(Node::default()).id();
    press(&mut app, outside, PointerButton::Secondary);
    assert_eq!(app.world().resource::<Reports>().closed, 0);
}

#[test]
fn escape_closes_the_whole_tree_from_a_submenu() {
    let mut app = app();
    let (_, _, sub) = open_with_submenu(&mut app);
    key(&mut app, sub, KeyCode::Escape, Key::Escape);
    assert!(!is_open(&mut app));
}

#[test]
fn a_submenu_row_has_a_popup_and_follows_its_expansion() {
    let mut app = app();
    open(&mut app);
    let more = row(&mut app, "more");
    let node = |app: &App, e: Entity| app.world().get::<AccessibilityNode>(e).unwrap().0.clone();

    let closed = node(&app, more);
    assert_eq!(closed.role(), Role::MenuItem);
    assert_eq!(closed.has_popup(), Some(accesskit::HasPopup::Menu));
    assert_eq!(closed.is_expanded(), Some(false));
    let a = row(&mut app, "a");
    let leaf = node(&app, a);
    assert_eq!(leaf.role(), Role::MenuItem);
    assert_eq!(leaf.has_popup(), None, "a leaf has no popup");

    hover(&mut app, more, true);
    step(&mut app, 5);
    let sub = submenu_of(&app, more).unwrap();
    assert_eq!(node(&app, more).is_expanded(), Some(true));
    let root_popup = root(&mut app);
    assert_eq!(
        node(&app, sub).role(),
        node(&app, root_popup).role(),
        "a submenu carries the same menu role as the root"
    );
    assert_eq!(node(&app, sub).role(), Role::MenuListPopup);

    hover(&mut app, more, false);
    step(&mut app, 6);
    assert_eq!(node(&app, more).is_expanded(), Some(false));
}

#[test]
fn clicking_a_submenu_row_opens_it_and_does_not_close_the_menu() {
    let mut app = app();
    open(&mut app);
    let more = row(&mut app, "more");
    app.world_mut().trigger(PointerClick {
        entity: more,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: Duration::ZERO,
        count: 1,
    });
    step(&mut app, 2);
    assert!(submenu_of(&app, more).is_some(), "click opened it at once");
    assert!(is_open(&mut app));
}
