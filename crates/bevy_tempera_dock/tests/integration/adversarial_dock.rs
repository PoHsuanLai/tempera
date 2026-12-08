//! Adversarial dock interaction: divider drags past their bounds, collapse and
//! restore, and keyboard activation of page chips.

use bevy::camera::NormalizedRenderTarget;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::FocusedInput;
use bevy::picking::events::{Pointer, PointerDrag};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::ComputedNode;
use bevy_tempera_dock::{
    ActivePage, Axis, Divider, DockLayout, DockTree, Page, PageChip, PageId, PageStrip,
    PaneRegistry, PaneSize, PaneVisibility, TemperaDockPlugin,
};

const TOTAL: f32 = 300.0;
const MIN: f32 = 60.0;
const IDS: [&str; 3] = ["a", "b", "c"];

fn built_app() -> App {
    let mut app = App::new();
    app.add_plugins(TemperaDockPlugin)
        .insert_resource(DockLayout::new(DockTree::split(
            Axis::Row,
            [
                DockTree::pane("a").flex(1.0).min_size(MIN),
                DockTree::pane("b").flex(1.0).min_size(MIN),
                DockTree::pane("c").flex(1.0).min_size(MIN),
            ],
        )));
    app.update();
    relayout(&mut app);
    app
}

fn flex(app: &App, id: &str) -> f32 {
    let e = app.world().resource::<PaneRegistry>().get(id).unwrap();
    match *app.world().get::<PaneSize>(e).unwrap() {
        PaneSize::Flex(f) => f,
        other => panic!("{id}: {other:?}"),
    }
}

/// Stand in for the layout pass: flex weights share TOTAL; hidden panes take none.
fn relayout(app: &mut App) -> Vec<f32> {
    let live: Vec<(Entity, f32)> = IDS
        .iter()
        .map(|id| app.world().resource::<PaneRegistry>().get(id).unwrap())
        .filter(|e| app.world().get::<PaneVisibility>(*e).copied() != Some(PaneVisibility::Hidden))
        .map(|e| match *app.world().get::<PaneSize>(e).unwrap() {
            PaneSize::Flex(f) => (e, f),
            other => panic!("{other:?}"),
        })
        .collect();
    let sum: f32 = live.iter().map(|(_, f)| f).sum();
    let mut sizes = vec![];
    for (e, f) in live {
        let w = TOTAL * f / sum;
        let mut c = app.world_mut().get_mut::<ComputedNode>(e).unwrap();
        c.size = Vec2::new(w, 100.0);
        c.inverse_scale_factor = 1.0;
        sizes.push(w);
    }
    sizes
}

fn drag_first_divider(app: &mut App, dx: f32) {
    let a = app.world().resource::<PaneRegistry>().get("a").unwrap();
    let split = app.world().get::<ChildOf>(a).unwrap().parent();
    let divider = app
        .world()
        .get::<Children>(split)
        .unwrap()
        .iter()
        .find(|c| app.world().get::<Divider>(*c).is_some())
        .unwrap();
    let pointer = Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 300,
                height: 100,
            },
            position: Vec2::ZERO,
        },
    );
    app.world_mut().trigger(PointerDrag {
        entity: divider,
        pointer,
        button: PointerButton::Primary,
        distance: Vec2::new(dx, 0.0),
        delta: Vec2::new(dx, 0.0),
    });
    app.update();
}

fn check(app: &mut App, what: &str) -> Vec<f32> {
    let sizes = relayout(app);
    for (id, s) in IDS.iter().zip(&sizes) {
        assert!(
            *s >= MIN - 0.01,
            "{what}: {id} is {s}px, under its {MIN}px minimum"
        );
    }
    let sum: f32 = sizes.iter().sum();
    assert!(
        (sum - TOTAL).abs() < 0.01,
        "{what}: panes sum to {sum}, not {TOTAL}"
    );
    sizes
}

#[test]
fn t13_dragging_past_min_and_max_keeps_every_pane_in_bounds_and_drag_back_restores() {
    let mut app = built_app();
    // Right in 5px steps, far past b's minimum (a can grow to 140).
    for i in 0..40 {
        drag_first_divider(&mut app, 5.0);
        check(&mut app, &format!("right step {i}"));
    }
    let sizes = check(&mut app, "after right");
    assert!(
        (sizes[0] - 140.0).abs() < 0.5,
        "a stops at 140 (b at its min): {sizes:?}"
    );
    // Left, past a's minimum.
    for i in 0..80 {
        drag_first_divider(&mut app, -5.0);
        check(&mut app, &format!("left step {i}"));
    }
    let sizes = check(&mut app, "after left");
    assert!(
        (sizes[0] - MIN).abs() < 0.5,
        "a stops at its min: {sizes:?}"
    );
    // And back to the middle.
    for _ in 0..8 {
        drag_first_divider(&mut app, 5.0);
        check(&mut app, "back");
    }
    let sizes = check(&mut app, "restored");
    assert!(
        (sizes[0] - 100.0).abs() < 0.5 && (sizes[1] - 100.0).abs() < 0.5,
        "restored: {sizes:?}"
    );

    // Capture reflects the live sizes.
    let captured = DockLayout::capture(app.world()).unwrap();
    for id in IDS {
        let f = captured
            .root
            .find_pane(id)
            .and_then(|p| p.size().flex())
            .unwrap();
        assert!(
            (f - flex(&app, id)).abs() < 1e-3,
            "{id}: captured {f} vs live {}",
            flex(&app, id)
        );
    }
}

#[test]
fn t13_collapse_and_restore_returns_the_pane_to_its_width() {
    let mut app = built_app();
    drag_first_divider(&mut app, 20.0);
    let before = check(&mut app, "dragged");
    let b = app.world().resource::<PaneRegistry>().get("b").unwrap();
    app.world_mut().entity_mut(b).insert(PaneVisibility::Hidden);
    app.update();
    assert_eq!(app.world().get::<Node>(b).unwrap().display, Display::None);
    app.world_mut().entity_mut(b).insert(PaneVisibility::Shown);
    app.update();
    assert_eq!(app.world().get::<Node>(b).unwrap().display, Display::Flex);
    let after = check(&mut app, "restored");
    for (x, y) in before.iter().zip(&after) {
        assert!((x - y).abs() < 0.01, "{before:?} vs {after:?}");
    }
}

#[test]
fn t14_chips_activate_with_enter_and_space() {
    let mut app = App::new();
    app.add_plugins(TemperaDockPlugin);
    let pane = app.world_mut().spawn(ActivePage::at("one")).id();
    for id in ["one", "two", "three"] {
        app.world_mut()
            .spawn((Page, PageId::from(id), Node::default(), ChildOf(pane)));
    }
    let strip = app.world_mut().spawn((PageStrip(pane), ChildOf(pane))).id();
    app.update();
    app.update();
    let chips: Vec<Entity> = app
        .world()
        .get::<Children>(strip)
        .unwrap()
        .iter()
        .filter(|c| app.world().get::<PageChip>(*c).is_some())
        .collect();
    assert_eq!(chips.len(), 3);
    let window = app.world_mut().spawn(Window::default()).id();
    // Chip order is the strip's business; activate each chip and require
    // that the three keypresses select three distinct pages, per key.
    for code in [KeyCode::Space, KeyCode::Enter] {
        let mut seen = vec![];
        for chip in &chips {
            app.world_mut().trigger(FocusedInput::new(
                *chip,
                KeyboardInput {
                    key_code: code,
                    logical_key: Key::Character("x".into()),
                    state: ButtonState::Pressed,
                    text: None,
                    repeat: false,
                    window,
                },
                window,
            ));
            app.update();
            seen.push(
                app.world()
                    .get::<ActivePage>(pane)
                    .unwrap()
                    .id()
                    .map(str::to_string),
            );
        }
        seen.sort();
        seen.dedup();
        assert_eq!(
            seen.len(),
            3,
            "{code:?} selects a distinct page per chip: {seen:?}"
        );
    }
}
