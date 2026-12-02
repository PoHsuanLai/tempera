//! Run with no theme plugin: behaviour alone.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::InputFocusPlugin;

use super::*;

#[derive(Resource, Default)]
struct Queries(Vec<(Entity, String, bool)>);

#[derive(Resource, Default)]
struct Activated(Vec<(Entity, String)>);

struct Palette {
    root: Entity,
    input: Entity,
    empty: Entity,
    groups: Vec<Entity>,
    items: Vec<Entity>,
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::input::InputPlugin)
        .add_plugins(InputFocusPlugin)
        .add_plugins(crate::command::CommandBehaviorPlugin)
        .init_resource::<Queries>()
        .init_resource::<Activated>()
        .add_observer(|on: On<ValueChange<String>>, mut q: ResMut<Queries>| {
            q.0.push((on.source, on.value.clone(), on.is_final));
        })
        .add_observer(|on: On<CommandActivated>, mut a: ResMut<Activated>| {
            a.0.push((on.palette, on.id.clone()));
        });
    app.update();
    app
}

/// Two groups: Files (`new` "New File", `open` "Open Folder" with keyword
/// "directory", `off` "Offline" disabled) and Edit (`copy` "Copy").
fn spawn(app: &mut App) -> Palette {
    let world = app.world_mut();
    let root = world.spawn((Command, Node::default())).id();
    let input = world
        .spawn((CommandInput, EditableText::default(), ChildOf(root)))
        .id();
    let list = world
        .spawn((CommandList, Node::default(), ChildOf(root)))
        .id();
    let empty = world
        .spawn((CommandEmpty, Node::default(), ChildOf(list)))
        .id();
    let mut groups = Vec::new();
    let mut items = Vec::new();
    for specs in [
        vec![
            CommandItemSpec::new("new").label("New File"),
            CommandItemSpec::new("open")
                .label("Open Folder")
                .keywords(["directory"]),
            CommandItemSpec::new("off").label("Offline").disabled(),
        ],
        vec![CommandItemSpec::new("copy").label("Copy")],
    ] {
        let group = world
            .spawn((CommandGroup, Node::default(), ChildOf(list)))
            .id();
        groups.push(group);
        for spec in specs {
            items.push(
                world
                    .spawn((
                        CommandItem::from_spec(&spec),
                        Node::default(),
                        ChildOf(group),
                    ))
                    .id(),
            );
        }
    }
    app.update();
    Palette {
        root,
        input,
        empty,
        groups,
        items,
    }
}

fn type_text(app: &mut App, p: &Palette, text: &str) {
    app.world_mut()
        .get_mut::<EditableText>(p.input)
        .unwrap()
        .editor_mut()
        .set_text(text);
    app.update();
    app.update();
}

fn key(app: &mut App, p: &Palette, code: KeyCode) {
    let window = app.world_mut().spawn(Window::default()).id();
    app.world_mut().trigger(FocusedInput::new(
        p.input,
        KeyboardInput {
            key_code: code,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        },
        window,
    ));
    app.update();
    app.update();
}

fn highlighted(app: &App, p: &Palette) -> Vec<Entity> {
    p.items
        .iter()
        .copied()
        .filter(|e| app.world().get::<Selected>(*e).is_some())
        .collect()
}

fn hidden(app: &App, e: Entity) -> bool {
    app.world().get::<CommandHidden>(e).is_some()
}

fn displayed(app: &App, e: Entity) -> bool {
    app.world().get::<Node>(e).unwrap().display != Display::None
}

#[test]
fn typing_emits_the_query_on_the_palette() {
    let mut app = app();
    let p = spawn(&mut app);
    assert!(
        app.world().resource::<Queries>().0.is_empty(),
        "nothing yet"
    );
    type_text(&mut app, &p, "fo");
    assert_eq!(
        app.world().resource::<Queries>().0,
        [(p.root, "fo".to_string(), false)]
    );
    assert_eq!(app.world().get::<CommandQuery>(p.root).unwrap().0, "fo");
    // The same text again is not a change.
    type_text(&mut app, &p, "fo");
    assert_eq!(app.world().resource::<Queries>().0.len(), 1);
}

#[test]
fn without_app_handling_nothing_is_hidden() {
    let mut app = app();
    let p = spawn(&mut app);
    type_text(&mut app, &p, "zzz");
    assert!(
        p.items
            .iter()
            .all(|e| !hidden(&app, *e) && displayed(&app, *e))
    );
    assert!(!displayed(&app, p.empty), "items are still visible");
}

/// What the docs show an app writing: a substring filter in one observer.
fn substring_filter(
    on: On<ValueChange<String>>,
    items: Query<(Entity, &CommandItem)>,
    mut commands: Commands,
) {
    for (item, spec) in &items {
        if spec.label.to_lowercase().contains(&on.value.to_lowercase()) {
            commands.entity(item).remove::<CommandHidden>();
        } else {
            commands.entity(item).insert(CommandHidden);
        }
    }
}

#[test]
fn an_app_filter_hides_items_groups_and_shows_the_placeholder() {
    let mut app = app();
    app.add_observer(substring_filter);
    let p = spawn(&mut app);
    let [new, open, off, copy] = p.items[..] else {
        panic!()
    };
    type_text(&mut app, &p, "FILE");
    assert_eq!(
        [new, open, off, copy].map(|e| hidden(&app, e)),
        [false, true, true, true]
    );
    assert!(displayed(&app, p.groups[0]));
    assert!(
        !displayed(&app, p.groups[1]),
        "a group with nothing visible hides"
    );
    type_text(&mut app, &p, "nothing matches this");
    assert!(displayed(&app, p.empty));
    type_text(&mut app, &p, "");
    assert!(p.items.iter().all(|e| !hidden(&app, *e)));
    assert!(!displayed(&app, p.empty));
}

#[test]
fn the_first_visible_item_is_highlighted_and_disabled_ones_never_are() {
    let mut app = app();
    let p = spawn(&mut app);
    assert_eq!(highlighted(&app, &p), [p.items[0]]);
}

#[test]
fn up_and_down_skip_hidden_and_disabled_items_and_wrap() {
    let mut app = app();
    let p = spawn(&mut app);
    let [new, open, off, copy] = p.items[..] else {
        panic!()
    };
    app.world_mut().entity_mut(open).insert(CommandHidden);
    app.update();
    app.update();
    assert_eq!(highlighted(&app, &p), [new]);

    key(&mut app, &p, KeyCode::ArrowDown);
    assert_eq!(highlighted(&app, &p), [copy], "hidden and disabled skipped");
    key(&mut app, &p, KeyCode::ArrowDown);
    assert_eq!(highlighted(&app, &p), [new], "wraps");
    key(&mut app, &p, KeyCode::ArrowUp);
    assert_eq!(highlighted(&app, &p), [copy], "wraps backwards");
    assert!(app.world().get::<Selected>(off).is_none());
}

#[test]
fn the_highlight_moves_to_the_first_visible_item_when_it_is_hidden() {
    let mut app = app();
    let p = spawn(&mut app);
    let [new, open, _, copy] = p.items[..] else {
        panic!()
    };
    key(&mut app, &p, KeyCode::ArrowDown);
    assert_eq!(highlighted(&app, &p), [open]);

    // The highlighted item is hidden: the first visible takes over.
    app.world_mut().entity_mut(open).insert(CommandHidden);
    app.update();
    app.update();
    assert_eq!(highlighted(&app, &p), [new]);

    // Still visible: the highlight stays put.
    key(&mut app, &p, KeyCode::ArrowDown);
    assert_eq!(highlighted(&app, &p), [copy]);
    app.world_mut().entity_mut(open).remove::<CommandHidden>();
    app.update();
    app.update();
    assert_eq!(highlighted(&app, &p), [copy]);

    // Everything hidden: no highlight, and Enter does nothing.
    for e in &p.items {
        app.world_mut().entity_mut(*e).insert(CommandHidden);
    }
    app.update();
    app.update();
    assert!(highlighted(&app, &p).is_empty());
    key(&mut app, &p, KeyCode::Enter);
    assert!(app.world().resource::<Activated>().0.is_empty());
}

#[test]
fn enter_activates_the_highlighted_item() {
    let mut app = app();
    let p = spawn(&mut app);
    key(&mut app, &p, KeyCode::Enter);
    key(&mut app, &p, KeyCode::ArrowDown);
    key(&mut app, &p, KeyCode::Enter);
    assert_eq!(
        app.world().resource::<Activated>().0,
        [(p.root, "new".to_string()), (p.root, "open".to_string())]
    );
}

#[test]
fn a_click_activates_an_item_unless_it_is_disabled() {
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::Pointer;
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use std::time::Duration;

    let mut app = app();
    let p = spawn(&mut app);
    for (item, expect) in [(p.items[3], 1), (p.items[2], 1)] {
        app.world_mut().trigger(PointerClick {
            entity: item,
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
            button: PointerButton::Primary,
            hit: HitData::new(item, 0.0, None, None),
            duration: Duration::from_millis(10),
            count: 1,
        });
        app.update();
        assert_eq!(app.world().resource::<Activated>().0.len(), expect);
    }
    assert_eq!(
        app.world().resource::<Activated>().0,
        [(p.root, "copy".to_string())]
    );
}

#[test]
fn match_ranges_are_kept_and_the_palette_never_touches_them() {
    let mut app = app();
    app.add_observer(substring_filter);
    let p = spawn(&mut app);
    let ranges = MatchRanges(vec![0..1, 4..6]);
    app.world_mut()
        .entity_mut(p.items[0])
        .insert(ranges.clone());
    type_text(&mut app, &p, "new");
    key(&mut app, &p, KeyCode::ArrowDown);
    assert_eq!(app.world().get::<MatchRanges>(p.items[0]), Some(&ranges));
}

#[test]
fn match_segments_clip_merge_and_ignore_bad_ranges() {
    let r = |v: Vec<Range<usize>>| MatchRanges(v);
    assert_eq!(
        r(vec![0..1, 4..6]).segments("New File"),
        [("N", true), ("ew ", false), ("Fi", true), ("le", false)]
    );
    assert_eq!(
        r(vec![2..4, 0..3, 3..3, 9..12]).segments("abcdef"),
        [("abcd", true), ("ef", false)],
        "overlaps merge; empty and out-of-bounds drop"
    );
    // "é" is two bytes: a range into its middle is not a character boundary.
    assert_eq!(r(vec![1..2, 1..2]).segments("é!"), [("é!", false)]);
    assert_eq!(r(vec![]).segments(""), []);
}

#[test]
fn accessibility_names_the_combobox_list_options_and_active_descendant() {
    let mut app = app();
    let p = spawn(&mut app);
    // The text input's own node, as `TextInput` would have given it.
    let role = |app: &App, e: Entity| app.world().get::<AccessibilityNode>(e).unwrap().0.role();
    assert_eq!(role(&app, p.input), Role::ComboBox);
    let list = app.world().get::<Children>(p.root).unwrap()[1];
    assert_eq!(role(&app, list), Role::ListBox);
    assert_eq!(role(&app, p.items[0]), Role::ListBoxOption);
    let node = &app.world().get::<AccessibilityNode>(p.items[2]).unwrap().0;
    assert_eq!(node.label(), Some("Offline"));
    assert!(node.is_disabled());

    let active = |app: &App| {
        app.world()
            .get::<AccessibilityNode>(p.input)
            .unwrap()
            .0
            .active_descendant()
    };
    assert_eq!(active(&app), Some(NodeId(p.items[0].to_bits())));
    assert_eq!(
        app.world().get::<ActiveDescendant>(p.input).unwrap().0,
        Some(p.items[0])
    );
    assert!(
        app.world()
            .get::<AccessibilityNode>(p.items[0])
            .unwrap()
            .0
            .is_selected()
            == Some(true)
    );

    key(&mut app, &p, KeyCode::ArrowDown);
    assert_eq!(active(&app), Some(NodeId(p.items[1].to_bits())));
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(p.items[0])
            .unwrap()
            .0
            .is_selected(),
        Some(false)
    );

    for e in &p.items {
        app.world_mut().entity_mut(*e).insert(CommandHidden);
    }
    app.update();
    app.update();
    assert_eq!(active(&app), None);
    assert_eq!(
        app.world().get::<ActiveDescendant>(p.input).unwrap().0,
        None
    );
}

#[test]
fn showing_the_palette_focuses_its_input() {
    let mut app = app();
    let input = app
        .world_mut()
        .spawn((CommandInput, EditableText::default()))
        .id();
    let palette = app
        .world_mut()
        .spawn((Command, InheritedVisibility::HIDDEN))
        .add_child(input)
        .id();
    app.update();
    assert_eq!(app.world().resource::<InputFocus>().get(), None);

    app.world_mut()
        .entity_mut(palette)
        .insert(InheritedVisibility::VISIBLE);
    app.update();
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(input));
}
