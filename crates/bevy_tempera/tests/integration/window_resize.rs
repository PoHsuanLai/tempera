//! A window that changes size and scale factor, with a real layout pass.
//!
//! `support::layout_host` stands up a `Window` entity and a camera that follows
//! it; `resize_window` changes the window's logical resolution and scale factor
//! the way a user dragging a corner or moving to a hi-dpi monitor does. These
//! tests walk the whole grid (400x300, 760x600, 1280x800, 1920x1080 at scale
//! 1.0, 1.5 and 2.0) and assert properties that must hold on every cell:
//!
//! - the dock's panes and dividers fill their split exactly, and a pane keeps
//!   its declared minimum while the window is big enough to allow it;
//! - an open select or dropdown stays inside the window;
//! - no laid-out node has a negative or NaN size or position.
//!
//! `ComputedNode` and `UiGlobalTransform` are in *physical* pixels; the
//! window's resolution is logical. Comparisons convert one way or the other
//! explicitly, because a test that compares them raw passes at scale 1.0 and
//! only fails on the monitor nobody tested.

use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::system::SystemState;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerPress, PointerRelease};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::update::update_clipping_system;
use bevy::ui::{ComputedNode, UiGlobalTransform, UiSystems};

use super::support::{layout_host, resize_window};

/// Logical window sizes of the grid.
const SIZES: [(f32, f32); 4] = [
    (400.0, 300.0),
    (760.0, 600.0),
    (1280.0, 800.0),
    (1920.0, 1080.0),
];
const SCALES: [f32; 3] = [1.0, 1.5, 2.0];

fn grid() -> impl Iterator<Item = (f32, f32, f32)> {
    SCALES
        .into_iter()
        .flat_map(|s| SIZES.into_iter().map(move |(w, h)| (w, h, s)))
}

/// The rectangle of a laid-out node, in logical pixels.
fn logical_rect(app: &App, e: Entity) -> (Vec2, Vec2) {
    let node = app.world().get::<ComputedNode>(e).expect("laid out");
    let centre = app
        .world()
        .get::<UiGlobalTransform>(e)
        .expect("laid out")
        .translation;
    let k = node.inverse_scale_factor;
    let half = node.size() * 0.5;
    ((centre - half) * k, (centre + half) * k)
}

#[cfg(feature = "dock")]
fn logical_size(app: &App, e: Entity) -> Vec2 {
    let node = app.world().get::<ComputedNode>(e).expect("laid out");
    node.size() * node.inverse_scale_factor
}

/// (c) Every laid-out node is finite and non-negative.
fn assert_sane_everywhere(app: &mut App, what: &str) {
    let mut q = app.world_mut().query::<(
        Entity,
        &ComputedNode,
        Option<&UiGlobalTransform>,
        Option<&Name>,
    )>();
    for (e, node, transform, name) in q.iter(app.world()) {
        let size = node.size();
        let label = name.map_or_else(|| format!("{e}"), |n| n.to_string());
        assert!(
            size.x.is_finite() && size.y.is_finite() && size.x >= 0.0 && size.y >= 0.0,
            "{what}: `{label}` has size {size:?}"
        );
        if let Some(t) = transform {
            assert!(
                t.translation.x.is_finite() && t.translation.y.is_finite(),
                "{what}: `{label}` is at {:?}",
                t.translation
            );
        }
    }
}

// ---------------------------------------------------------------------------
// (a) The dock
// ---------------------------------------------------------------------------

#[cfg(feature = "dock")]
mod dock {
    use super::*;
    use bevy_tempera_dock::{
        Axis, DividerThickness, DockLayout, DockMinSize, DockRoot, DockTree, PaneRegistry, Split,
        TemperaDockPlugin,
    };

    const LEFT_MIN: f32 = 150.0;
    const MAIN_MIN: f32 = 300.0;
    const RIGHT_MIN: f32 = 150.0;
    const BAR: f32 = 32.0;

    fn dock_host(w: f32, h: f32, s: f32) -> App {
        let mut app = layout_host(w, h, s);
        app.insert_resource(DockLayout::new(DockTree::split(
            Axis::Column,
            [
                DockTree::pane("bar").fixed(BAR),
                DockTree::split(
                    Axis::Row,
                    [
                        DockTree::pane("left").flex(1.0).min_size(LEFT_MIN),
                        DockTree::pane("main").flex(2.0).min_size(MAIN_MIN),
                        DockTree::pane("right").flex(1.0).min_size(RIGHT_MIN),
                    ],
                )
                .flex(1.0),
            ],
        )));
        app.add_plugins(TemperaDockPlugin);
        for _ in 0..3 {
            app.update();
        }
        app
    }

    fn pane(app: &App, id: &str) -> Entity {
        app.world().resource::<PaneRegistry>().get(id).unwrap()
    }

    /// The row split's children, in order, panes and dividers alike.
    fn row_children(app: &mut App) -> (Entity, Vec<Entity>) {
        let mut q = app.world_mut().query::<(Entity, &Split, &Children)>();
        let (e, _, kids) = q
            .iter(app.world())
            .find(|(_, s, _)| s.axis == Axis::Row)
            .expect("the row split");
        (e, kids.iter().collect())
    }

    /// Everything that must hold at one window size.
    fn check(app: &mut App, w: f32, h: f32, s: f32) {
        let at = format!("{w}x{h}@{s}");
        assert_sane_everywhere(app, &at);

        // The root fills the window.
        let root = app
            .world_mut()
            .query_filtered::<Entity, With<DockRoot>>()
            .single(app.world())
            .unwrap();
        let root_size = logical_size(app, root);
        assert!(
            (root_size.x - w).abs() < 1.0 && (root_size.y - h).abs() < 1.0,
            "{at}: dock root is {root_size:?}"
        );

        // Column: the bar, its divider and the row split fill the height.
        let (row, kids) = row_children(app);
        let bar = logical_size(app, pane(app, "bar"));
        let row_size = logical_size(app, row);
        assert!((bar.y - BAR).abs() < 1.0, "{at}: bar is {bar:?}");
        let column: Vec<Entity> = {
            let mut q = app.world_mut().query::<(&Split, &Children)>();
            let (_, kids) = q
                .iter(app.world())
                .find(|(s, _)| s.axis == Axis::Column)
                .expect("the column split");
            kids.iter().collect()
        };
        let column_total: f32 = column.iter().map(|k| logical_size(app, *k).y).sum();
        assert!(
            (column_total - h).abs() < 1.0,
            "{at}: column children sum to {column_total}, the window is {h}"
        );
        assert!(row_size.y > 0.0, "{at}: the row split collapsed");

        // Row: panes and dividers fill the width exactly while the minimums
        // fit; past that they overflow the split (and the root clips them).
        let dividers = 2.0 * app.world().resource::<DividerThickness>().0;
        let fits = w >= LEFT_MIN + MAIN_MIN + RIGHT_MIN + dividers;
        let total: f32 = kids.iter().map(|k| logical_size(app, *k).x).sum();
        if fits {
            assert!(
                (total - row_size.x).abs() < 1.0,
                "{at}: row children sum to {total}, the split is {}",
                row_size.x
            );
        } else {
            assert!(
                total > row_size.x + 1.0,
                "{at}: row children sum to {total}, expected overflow of {}",
                row_size.x
            );
        }
        assert!(
            (row_size.x - w).abs() < 1.0,
            "{at}: split is {}",
            row_size.x
        );

        // Minimums are a layout constraint: they hold at every size.
        for (id, min) in [("left", LEFT_MIN), ("main", MAIN_MIN), ("right", RIGHT_MIN)] {
            let got = logical_size(app, pane(app, id)).x;
            assert!(got + 0.5 >= min, "{at}: `{id}` is {got}, minimum {min}");
        }
    }

    #[test]
    fn panes_fill_the_container_across_the_whole_grid() {
        for (w, h, s) in grid() {
            let mut app = dock_host(w, h, s);
            check(&mut app, w, h, s);
        }
    }

    #[test]
    fn shrinking_below_the_minimums_and_growing_back_recovers() {
        // One app, walked through every size at every scale, big to small to
        // big, so a cell is checked both on the way down and on the way up.
        for s in SCALES {
            let mut app = dock_host(1920.0, 1080.0, s);
            check(&mut app, 1920.0, 1080.0, s);
            let path = [
                (1280.0, 800.0),
                (760.0, 600.0),
                (400.0, 300.0),
                (760.0, 600.0),
                (1280.0, 800.0),
                (1920.0, 1080.0),
            ];
            for (w, h) in path {
                resize_window(&mut app, w, h, s);
                resize_window(&mut app, w, h, s);
                check(&mut app, w, h, s);
            }
            // Back where it started, the proportions are what a fresh dock has.
            let fresh = dock_host(1920.0, 1080.0, s);
            for id in ["left", "main", "right"] {
                let a = logical_size(&app, pane(&app, id));
                let b = logical_size(&fresh, pane(&fresh, id));
                assert!(
                    (a - b).abs().max_element() < 1.0,
                    "scale {s}: `{id}` came back as {a:?}, a fresh dock has {b:?}"
                );
            }
        }
    }

    #[test]
    fn a_pane_keeps_its_minimum_when_the_window_shrinks_below_the_sum() {
        // Below 616px the three minimums and two dividers cannot all fit. The
        // panes stay at their minimums and the root clips the overflow.
        let mut app = dock_host(1280.0, 800.0, 1.0);
        resize_window(&mut app, 400.0, 300.0, 1.0);
        resize_window(&mut app, 400.0, 300.0, 1.0);
        let mut sum = 0.0;
        for (id, min) in [("left", LEFT_MIN), ("main", MAIN_MIN), ("right", RIGHT_MIN)] {
            let got = logical_size(&app, pane(&app, id)).x;
            assert!(
                got + 0.5 >= min,
                "`{id}` is {got} wide, its minimum is {min}"
            );
            sum += got;
        }
        // Panes alone (without dividers) already exceed the 400px container...
        assert!(sum > 400.0, "panes sum to {sum}, expected overflow of 400");

        // ...and the root clips what sticks out.
        let root = app
            .world_mut()
            .query_filtered::<Entity, With<DockRoot>>()
            .single(app.world())
            .unwrap();
        let node = app.world().get::<Node>(root).unwrap();
        assert_eq!(node.overflow, Overflow::clip());
        assert!((logical_size(&app, root).x - 400.0).abs() < 1.0);
    }

    #[test]
    fn dock_min_size_is_the_total_the_window_needs() {
        // Column[bar 32, divider, Row[left 150, div, main 300, div, right 150]]:
        // wide enough for the row, tall enough for the bar and a divider.
        let div = DividerThickness::default().0;
        let mut app = dock_host(1280.0, 800.0, 1.0);
        let root = *app
            .world_mut()
            .query_filtered::<&DockMinSize, With<DockRoot>>()
            .single(app.world())
            .expect("DockMinSize on the root");
        assert_eq!(
            root.0,
            Vec2::new(LEFT_MIN + MAIN_MIN + RIGHT_MIN + 2.0 * div, BAR + div)
        );
    }
}

// ---------------------------------------------------------------------------
// (b) Popovers
// ---------------------------------------------------------------------------

mod popover {
    use super::*;
    use bevy_tempera::context_menu::{ContextMenuStylePlugin, MenuItemSpec};
    use bevy_tempera::dropdown_menu::{
        DropdownButton, DropdownMenuStylePlugin, DropdownPopup, DropdownStyle, spawn_dropdown,
    };
    use bevy_tempera::select::{
        SelectButton, SelectOption, SelectPopup, SelectStyle, SelectStylePlugin, spawn_select,
    };

    fn popover_host(w: f32, h: f32, s: f32) -> App {
        let mut app = layout_host(w, h, s);
        app.add_plugins((
            bevy_tempera::theme::TemperaThemePlugin,
            bevy_tempera::kbd::KbdStylePlugin,
            ContextMenuStylePlugin,
            DropdownMenuStylePlugin,
            SelectStylePlugin,
        ));
        app.configure_sets(PostUpdate, UiSystems::PostLayout.after(UiSystems::Layout));
        app.add_systems(
            PostUpdate,
            update_clipping_system.in_set(UiSystems::PostLayout),
        );
        app.update();
        app
    }

    fn place(app: &mut App, e: Entity, x: f32, y: f32) {
        let mut node = app.world_mut().get_mut::<Node>(e).unwrap();
        node.position_type = PositionType::Absolute;
        node.left = Val::Px(x);
        node.top = Val::Px(y);
        app.update();
    }

    fn pointer(w: f32, h: f32, s: f32) -> Pointer {
        Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: (w * s) as u32,
                    height: (h * s) as u32,
                },
                position: Vec2::ZERO,
            },
        )
    }

    fn click(app: &mut App, e: Entity, (w, h, s): (f32, f32, f32)) {
        app.world_mut().trigger(PointerPress {
            entity: e,
            pointer: pointer(w, h, s),
            button: PointerButton::Primary,
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
            count: 1,
        });
        for _ in 0..3 {
            app.update();
        }
        app.world_mut().trigger(PointerRelease {
            entity: e,
            pointer: pointer(w, h, s),
            button: PointerButton::Primary,
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        });
        app.update();
    }

    fn select(app: &mut App) -> (Entity, Entity) {
        let world = app.world_mut();
        let mut state: SystemState<(Commands, SelectStyle)> = SystemState::new(world);
        let root = {
            let (mut commands, style) = state.get(world).unwrap();
            spawn_select(
                &mut commands,
                &style,
                ["alpha", "beta", "gamma", "delta"]
                    .into_iter()
                    .map(|id| SelectOption {
                        id: id.into(),
                        label: id.to_uppercase(),
                    })
                    .collect(),
                "beta",
            )
        };
        state.apply(world);
        let button = app
            .world()
            .get::<Children>(root)
            .unwrap()
            .iter()
            .find(|c| app.world().get::<SelectButton>(*c).is_some())
            .unwrap();
        (root, button)
    }

    fn dropdown(app: &mut App) -> (Entity, Entity) {
        let world = app.world_mut();
        let mut state: SystemState<(Commands, DropdownStyle)> = SystemState::new(world);
        let root = {
            let (mut commands, style) = state.get(world).unwrap();
            spawn_dropdown(
                &mut commands,
                &style,
                "File",
                vec![
                    MenuItemSpec::new("new").label("New"),
                    MenuItemSpec::new("open").label("Open"),
                    MenuItemSpec::new("save").label("Save"),
                ],
            )
        };
        state.apply(world);
        let button = app
            .world()
            .get::<Children>(root)
            .unwrap()
            .iter()
            .find(|c| app.world().get::<DropdownButton>(*c).is_some())
            .unwrap();
        (root, button)
    }

    /// Anchor positions (logical, top-left of the control) that stress each
    /// edge: the corner, the far corner, mid-right, mid-bottom.
    fn anchors(w: f32, h: f32) -> [(f32, f32); 5] {
        [
            (0.0, 0.0),
            (w - 120.0, h - 40.0),
            (w - 120.0, h / 2.0),
            (w / 2.0, h - 40.0),
            (w / 2.0, h / 2.0),
        ]
    }

    fn assert_inside(app: &App, popup: Entity, w: f32, h: f32, what: &str) {
        let (min, max) = logical_rect(app, popup);
        assert!(
            min.x >= -0.5 && min.y >= -0.5 && max.x <= w + 0.5 && max.y <= h + 0.5,
            "{what}: popup {min:?}..{max:?} leaves the {w}x{h} window"
        );
    }

    #[test]
    fn an_open_select_stays_inside_the_window_across_the_grid() {
        for cell in grid() {
            let (w, h, s) = cell;
            for (x, y) in anchors(w, h) {
                let mut app = popover_host(w, h, s);
                let (root, button) = select(&mut app);
                place(&mut app, root, x, y);
                click(&mut app, button, cell);
                let popup = app
                    .world_mut()
                    .query_filtered::<Entity, With<SelectPopup>>()
                    .single(app.world())
                    .unwrap_or_else(|_| panic!("{w}x{h}@{s} ({x},{y}): the select did not open"));
                let what = format!("select {w}x{h}@{s} anchor ({x},{y})");
                assert_inside(&app, popup, w, h, &what);
                assert_sane_everywhere(&mut app, &what);
            }
        }
    }

    #[test]
    fn an_open_dropdown_stays_inside_the_window_across_the_grid() {
        for cell in grid() {
            let (w, h, s) = cell;
            for (x, y) in anchors(w, h) {
                let mut app = popover_host(w, h, s);
                let (root, button) = dropdown(&mut app);
                place(&mut app, root, x, y);
                click(&mut app, button, cell);
                let popup = app
                    .world_mut()
                    .query_filtered::<Entity, With<DropdownPopup>>()
                    .single(app.world())
                    .unwrap_or_else(|_| panic!("{w}x{h}@{s} ({x},{y}): the dropdown did not open"));
                let what = format!("dropdown {w}x{h}@{s} anchor ({x},{y})");
                assert_inside(&app, popup, w, h, &what);
                assert_sane_everywhere(&mut app, &what);
            }
        }
    }

    #[test]
    fn a_popup_open_while_the_window_shrinks_follows_it_inside() {
        for s in SCALES {
            let start = (1920.0, 1080.0, s);
            let mut app = popover_host(start.0, start.1, s);
            let (root, button) = select(&mut app);
            // Near the far corner of the big window, so shrinking strands it.
            place(&mut app, root, 1700.0, 1000.0);
            click(&mut app, button, start);
            for (w, h) in [(1280.0, 800.0), (760.0, 600.0), (400.0, 300.0)] {
                // The anchor's own position is the app's; keep it on screen.
                place(&mut app, root, (w - 120.0_f32).min(1700.0), h - 40.0);
                resize_window(&mut app, w, h, s);
                resize_window(&mut app, w, h, s);
                let popup = app
                    .world_mut()
                    .query_filtered::<Entity, With<SelectPopup>>()
                    .single(app.world())
                    .unwrap_or_else(|_| panic!("{w}x{h}@{s}: the popup closed on resize"));
                let what = format!("resize to {w}x{h}@{s}");
                assert_inside(&app, popup, w, h, &what);
                assert_sane_everywhere(&mut app, &what);
            }
        }
    }
}

#[test]
fn the_grid_is_what_the_module_says_it_is() {
    assert_eq!(grid().count(), 12);
}
