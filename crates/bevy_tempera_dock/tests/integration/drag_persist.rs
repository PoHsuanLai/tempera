//! A divider drag is the user's arrangement, and must outlive everything that
//! rebuilds or saves the layout.
//!
//! The drag writes the live `PaneSize` / `Node`. `DockLayout` is what
//! `capture` saves and what `build_dock` rebuilds from, so a drag that never
//! reached it was lost on the next save and undone by the next unrelated edit.

use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::system::RunSystemOnce;
use bevy::picking::events::{Pointer, PointerDrag};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::ComputedNode;
use bevy_tempera_dock::{
    Axis, Divider, DockCommands, DockLayout, DockTree, PaneRegistry, PaneSize, TemperaDockPlugin,
};

fn row_of_three() -> DockLayout {
    DockLayout::new(DockTree::split(
        Axis::Row,
        [
            DockTree::pane("a").flex(1.0),
            DockTree::pane("b").flex(1.0),
            DockTree::pane("c").flex(1.0),
        ],
    ))
}

/// A built dock whose panes measure 100 logical pixels wide, as a layout pass
/// would have left them.
fn built_app() -> App {
    let mut app = App::new();
    app.add_plugins(TemperaDockPlugin)
        .insert_resource(row_of_three());
    app.update();
    let panes: Vec<Entity> = ["a", "b", "c"]
        .iter()
        .map(|id| app.world().resource::<PaneRegistry>().get(id).unwrap())
        .collect();
    for pane in panes {
        let mut computed = app.world_mut().get_mut::<ComputedNode>(pane).unwrap();
        computed.size = Vec2::new(100.0, 100.0);
        computed.inverse_scale_factor = 1.0;
    }
    app
}

/// Drag the first divider (between `a` and `b`) by `dx` logical pixels.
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
}

fn flex_of(layout: &DockLayout, id: &str) -> f32 {
    layout
        .root
        .find_pane(id)
        .and_then(|p| p.size().flex())
        .unwrap()
}

#[test]
fn a_drag_is_captured() {
    let mut app = built_app();
    drag_first_divider(&mut app, 50.0);
    app.update();

    // The live panes moved...
    let a = app.world().resource::<PaneRegistry>().get("a").unwrap();
    assert_eq!(
        *app.world().get::<PaneSize>(a).unwrap(),
        PaneSize::Flex(1.5)
    );

    // ...and so must what is saved.
    let captured = DockLayout::capture(app.world()).unwrap();
    assert_eq!(flex_of(&captured, "a"), 1.5);
    assert_eq!(flex_of(&captured, "b"), 0.5);
    assert_eq!(flex_of(&captured, "c"), 1.0);
}

#[test]
fn a_drag_survives_an_unrelated_dock_edit() {
    let mut app = built_app();
    drag_first_divider(&mut app, 50.0);
    app.update();

    // Editing the layout rebuilds from the tree; the drag must be in it.
    fn remove_c(mut dock: DockCommands) {
        dock.remove_pane("c");
    }
    app.world_mut().run_system_once(remove_c).unwrap();
    app.update();

    let a = app.world().resource::<PaneRegistry>().get("a").unwrap();
    let b = app.world().resource::<PaneRegistry>().get("b").unwrap();
    assert_eq!(
        *app.world().get::<PaneSize>(a).unwrap(),
        PaneSize::Flex(1.5),
        "the rebuild reverted the drag"
    );
    assert_eq!(
        *app.world().get::<PaneSize>(b).unwrap(),
        PaneSize::Flex(0.5)
    );
}

#[test]
fn dock_types_are_registered_for_reflection() {
    use bevy::ecs::reflect::{ReflectComponent, ReflectResource};
    use std::any::TypeId;
    use bevy_tempera_dock::{PaneId, PaneRegistry};

    let mut app = App::new();
    app.add_plugins(TemperaDockPlugin);
    let registry = app.world().resource::<AppTypeRegistry>().read();
    assert!(
        registry
            .get_type_data::<ReflectComponent>(TypeId::of::<PaneId>())
            .is_some()
    );
    assert!(
        registry
            .get_type_data::<ReflectResource>(TypeId::of::<DockLayout>())
            .is_some()
    );
    assert!(
        registry
            .get_type_data::<ReflectResource>(TypeId::of::<PaneRegistry>())
            .is_some()
    );
}
