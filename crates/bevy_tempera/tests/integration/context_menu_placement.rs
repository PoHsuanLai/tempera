//! Where a context menu lands and how it goes away, with a real layout pass.
//!
//! Placement is Bevy's `Popover` against a zero-size anchor at the cursor, so
//! the menu opens right and down and flips left and up at the render target's
//! edges. There is no window in this app at all: if anything still read
//! `PrimaryWindow`, nothing would open.
//!
//! The camera's target is 1000x1000.

use std::time::Duration;

use bevy::camera::NormalizedRenderTarget;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus, InputFocusPlugin};
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerPress};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::update::update_clipping_system;
use bevy::ui::{CalculatedClip, ComputedNode, OverrideClip, UiGlobalTransform, UiSystems};
use bevy::ui_widgets::MenuPlugin;
use bevy::ui_widgets::popover::PopoverPlugin;
use bevy_tempera::context_menu::{
    ContextMenuStylePlugin, MenuAnchor, MenuClosed, MenuItemSpec, MenuRequest, MenuRootMarker,
    OpenContextMenu, OpenSubMenu, TemperaMenuItem,
};

use super::layout_containment::layout_app;

/// How many `MenuClosed` events fired.
#[derive(Resource, Default)]
struct ClosedCount(usize);

pub(crate) fn menu_app() -> App {
    let mut app = layout_app();
    app.add_plugins(bevy::time::TimePlugin)
        .add_plugins(bevy::asset::AssetPlugin::default())
        .add_plugins(bevy::text::TextPlugin)
        .add_plugins(bevy::input::InputPlugin)
        .add_plugins((InputFocusPlugin, MenuPlugin, PopoverPlugin))
        .add_plugins(bevy_tempera::theme::TemperaThemePlugin)
        .add_plugins(bevy_tempera::kbd::KbdStylePlugin)
        .add_plugins(ContextMenuStylePlugin)
        .init_resource::<ClosedCount>()
        .add_observer(|_: On<MenuClosed>, mut n: ResMut<ClosedCount>| n.0 += 1)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            50,
        )));
    app.configure_sets(PostUpdate, UiSystems::PostLayout.after(UiSystems::Layout));
    app.add_systems(
        PostUpdate,
        update_clipping_system.in_set(UiSystems::PostLayout),
    );
    app.update();
    app
}

fn items() -> Vec<MenuItemSpec> {
    vec![
        MenuItemSpec::new("rename").label("Rename"),
        MenuItemSpec::new("more").label("More").children(vec![
            MenuItemSpec::new("copy").label("Copy path"),
            MenuItemSpec::new("reveal").label("Reveal"),
        ]),
        MenuItemSpec::new("delete")
            .label("Delete")
            .destructive()
            .separator_before(),
    ]
}

fn open_at(app: &mut App, x: f32, y: f32) -> Entity {
    app.world_mut()
        .write_message(OpenContextMenu(MenuRequest::new(Vec2::new(x, y), items())));
    for _ in 0..3 {
        app.update();
    }
    popup(app)
}

fn popup(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<MenuRootMarker>>()
        .single(app.world())
        .expect("one open menu")
}

fn is_open(app: &mut App) -> bool {
    app.world_mut()
        .query_filtered::<(), With<MenuAnchor>>()
        .iter(app.world())
        .count()
        == 1
}

/// (min, max) of a laid-out node in logical pixels.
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

fn row(app: &mut App, id: &str) -> Entity {
    app.world_mut()
        .query::<(Entity, &TemperaMenuItem)>()
        .iter(app.world())
        .find(|(_, item)| item.id == id)
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("no row `{id}`"))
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
    app.update();
}

#[test]
fn it_opens_below_and_right_of_the_cursor() {
    let mut app = menu_app();
    let popup = open_at(&mut app, 200.0, 300.0);
    let (min, max) = rect(&app, popup);
    assert!(near(min.x, 200.0) && near(min.y, 300.0), "min {min:?}");
    assert!(max.x > min.x && max.y > min.y);
}

#[test]
fn it_flips_to_the_left_at_the_right_edge() {
    let mut app = menu_app();
    let popup = open_at(&mut app, 900.0, 300.0);
    let (min, max) = rect(&app, popup);
    // Below-end: the menu's right edge sits on the cursor.
    assert!(near(max.x, 900.0), "right edge {max:?}");
    assert!(min.x >= 0.0);
    assert!(near(min.y, 300.0), "still below the cursor: {min:?}");
}

#[test]
fn it_flips_above_at_the_bottom_edge() {
    let mut app = menu_app();
    let popup = open_at(&mut app, 200.0, 980.0);
    let (min, max) = rect(&app, popup);
    assert!(near(max.y, 980.0), "bottom edge {max:?}");
    assert!(min.y >= 0.0);
    assert!(near(min.x, 200.0), "still right of the cursor: {min:?}");
}

#[test]
fn it_flips_both_ways_in_the_corner() {
    let mut app = menu_app();
    let popup = open_at(&mut app, 990.0, 990.0);
    let (_, max) = rect(&app, popup);
    assert!(near(max.x, 990.0) && near(max.y, 990.0), "max {max:?}");
}

#[test]
fn it_stays_inside_the_window_margin() {
    let mut app = menu_app();
    // A menu that fits neither way would pick the least bad; this one fits
    // above-end at the corner, and must not poke past the edge.
    let popup = open_at(&mut app, 1000.0, 1000.0);
    let (min, max) = rect(&app, popup);
    assert!(min.x >= 0.0 && min.y >= 0.0 && max.x <= 1000.0 && max.y <= 1000.0);
}

#[test]
fn a_left_click_outside_closes_it() {
    let mut app = menu_app();
    open_at(&mut app, 200.0, 300.0);
    let outside = app.world_mut().spawn(Node::default()).id();
    press(&mut app, outside, PointerButton::Primary);
    assert!(!is_open(&mut app));
}

#[test]
fn a_right_click_outside_closes_it() {
    let mut app = menu_app();
    open_at(&mut app, 200.0, 300.0);
    let outside = app.world_mut().spawn(Node::default()).id();
    press(&mut app, outside, PointerButton::Secondary);
    assert!(!is_open(&mut app));
    assert_eq!(
        app.world().resource::<ClosedCount>().0,
        1,
        "closing is reported"
    );
}

#[test]
fn a_right_click_on_the_menu_does_not_close_it() {
    let mut app = menu_app();
    let popup = open_at(&mut app, 200.0, 300.0);
    let rename = row(&mut app, "rename");
    press(&mut app, rename, PointerButton::Secondary);
    press(&mut app, popup, PointerButton::Secondary);
    assert!(is_open(&mut app));
}

#[test]
fn bevys_focus_loss_still_closes_it() {
    // The path a left-click takes where clicking moves focus. Checked so the
    // two tests above are not the only thing standing between a menu and
    // staying open.
    let mut app = menu_app();
    open_at(&mut app, 200.0, 300.0);
    assert!(is_open(&mut app), "the premise: it survives frames");
    let outside = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(outside, FocusCause::Navigated);
    app.update();
    app.update();
    assert!(!is_open(&mut app));
}

#[test]
fn escape_closes_it() {
    let mut app = menu_app();
    let popup = open_at(&mut app, 200.0, 300.0);
    let window = app.world_mut().spawn_empty().id();
    app.world_mut().trigger(FocusedInput::new(
        popup,
        KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        },
        window,
    ));
    app.update();
    assert!(!is_open(&mut app));
}

/// A clipping node that covers `(x, y)`, spawned before the menu opens.
fn clipper_over(app: &mut App, x: f32, y: f32) -> Entity {
    app.world_mut()
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(x - 10.0),
            top: Val::Px(y - 10.0),
            width: Val::Px(40.0),
            height: Val::Px(40.0),
            overflow: Overflow::clip(),
            ..default()
        })
        .id()
}

#[test]
fn a_clipping_node_under_the_cursor_does_not_clip_the_menu() {
    let mut app = menu_app();
    clipper_over(&mut app, 400.0, 400.0);
    let popup = open_at(&mut app, 400.0, 400.0);
    assert!(
        app.world().get::<CalculatedClip>(popup).is_none(),
        "the menu was cut off by a clipping node it merely overlaps"
    );
    let (min, max) = rect(&app, popup);
    assert!(
        max.x - min.x > 100.0,
        "the menu keeps its own size: {min:?}..{max:?}"
    );
}

fn open_submenu(app: &mut App, id: &str) -> Entity {
    let item = row(app, id);
    app.world_mut().entity_mut(item).insert(Hovered(true));
    for _ in 0..5 {
        app.update();
    }
    app.world()
        .get::<OpenSubMenu>(item)
        .and_then(OpenSubMenu::popup)
        .expect("hover opened the submenu")
}

#[test]
fn a_submenu_is_not_clipped_by_a_menu_that_clips() {
    // A long menu that scrolls or clips is the realistic case: the submenu is
    // a child of a row of a clipping popup, and sticks out of it by design.
    let mut app = menu_app();
    let popup = open_at(&mut app, 200.0, 300.0);
    app.world_mut().get_mut::<Node>(popup).unwrap().overflow = Overflow::clip();
    app.update();
    let sub = open_submenu(&mut app, "more");
    app.update();

    assert!(app.world().get::<OverrideClip>(sub).is_some());
    assert!(
        app.world().get::<CalculatedClip>(sub).is_none(),
        "the clipping parent menu cut the submenu off"
    );
    let (_, root_max) = rect(&app, popup);
    let (sub_min, _) = rect(&app, sub);
    assert!(sub_min.x >= root_max.x - 10.0, "to the right of the menu");
}

#[test]
fn without_the_override_the_clipping_menu_would_clip_its_submenu() {
    // The control for the test above, as the tooltip's has one.
    let mut app = menu_app();
    let popup = open_at(&mut app, 200.0, 300.0);
    app.world_mut().get_mut::<Node>(popup).unwrap().overflow = Overflow::clip();
    app.update();
    let sub = open_submenu(&mut app, "more");
    app.world_mut().entity_mut(sub).remove::<OverrideClip>();
    app.update();
    assert!(
        app.world().get::<CalculatedClip>(sub).is_some(),
        "Bevy no longer clips absolute children of an Overflow::clip ancestor"
    );
}

#[test]
fn a_submenu_opens_to_the_right_of_its_row() {
    let mut app = menu_app();
    let popup = open_at(&mut app, 200.0, 300.0);
    let more = row(&mut app, "more");
    let sub = open_submenu(&mut app, "more");
    let (r_min, r_max) = rect(&app, more);
    let (s_min, s_max) = rect(&app, sub);
    let (p_min, p_max) = rect(&app, popup);
    assert!(s_min.x >= r_max.x - 1.0, "right of the row: {s_min:?}");
    assert!(near(s_min.y, r_min.y), "top-aligned with the row");
    assert!(s_max.x > p_max.x && p_min.x < s_min.x);
}

#[test]
fn a_submenu_falls_back_to_the_left_at_the_right_edge() {
    let mut app = menu_app();
    // The root fits (x 700..920); a submenu to its right (920..1140) does not.
    let popup = open_at(&mut app, 700.0, 300.0);
    let sub = open_submenu(&mut app, "more");
    let (p_min, _) = rect(&app, popup);
    let (s_min, s_max) = rect(&app, sub);
    assert!(s_max.x <= p_min.x + 10.0, "left of the menu: {s_max:?}");
    assert!(s_min.x >= 0.0);
}
