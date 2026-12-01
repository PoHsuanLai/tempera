//! Run with no theme plugin: behaviour alone.

use bevy::ui_widgets::{CheckboxPlugin, ToggleChecked, ValueChange, checkbox_self_update};

use super::*;

#[derive(Resource, Default)]
struct Proposed(Vec<(Entity, bool, bool)>);

struct Parts {
    card: Entity,
    header: Entity,
    body: Entity,
}

fn app(self_update: bool) -> App {
    let mut app = App::new();
    app.add_plugins((CardBehaviorPlugin, CheckboxPlugin))
        .init_resource::<Proposed>()
        .add_observer(|on: On<ValueChange<bool>>, mut p: ResMut<Proposed>| {
            p.0.push((on.source, on.value, on.is_final));
        });
    if self_update {
        app.add_observer(checkbox_self_update);
    }
    app
}

fn spawn(app: &mut App, expanded: bool) -> Parts {
    let world = app.world_mut();
    let card = world.spawn((Card, Node::default())).id();
    let mut header = world.spawn((CardHeader, Node::default(), ChildOf(card)));
    if expanded {
        header.insert(Checked);
    }
    let header = header.id();
    let body = world.spawn((CardBody, Node::default(), ChildOf(card))).id();
    app.update();
    Parts { card, header, body }
}

fn display(app: &App, body: Entity) -> Display {
    app.world().get::<Node>(body).unwrap().display
}

fn expanded_a11y(app: &App, header: Entity) -> Option<bool> {
    app.world()
        .get::<AccessibilityNode>(header)
        .unwrap()
        .0
        .is_expanded()
}

#[test]
fn the_body_follows_the_headers_checked_state() {
    let mut app = app(false);
    let open = spawn(&mut app, true);
    let shut = spawn(&mut app, false);
    assert_eq!(display(&app, open.body), Display::Flex);
    assert_eq!(display(&app, shut.body), Display::None);
    assert_eq!(expanded_a11y(&app, open.header), Some(true));
    assert_eq!(expanded_a11y(&app, shut.header), Some(false));
}

#[test]
fn removing_and_adding_checked_reaches_the_body() {
    // `Changed` does not fire on removal, and collapsing *is* a removal.
    let mut app = app(false);
    let p = spawn(&mut app, true);
    app.world_mut().entity_mut(p.header).remove::<Checked>();
    app.update();
    assert_eq!(display(&app, p.body), Display::None);
    assert_eq!(expanded_a11y(&app, p.header), Some(false));
    app.world_mut().entity_mut(p.header).insert(Checked);
    app.update();
    assert_eq!(display(&app, p.body), Display::Flex);
    assert_eq!(expanded_a11y(&app, p.header), Some(true));
}

#[test]
fn toggling_the_header_proposes_and_does_not_change_without_self_update() {
    let mut app = app(false);
    let p = spawn(&mut app, true);
    app.world_mut().trigger(ToggleChecked { entity: p.header });
    app.update();
    assert_eq!(
        app.world().resource::<Proposed>().0,
        [(p.header, false, true)],
        "proposes the new expanded state"
    );
    assert!(app.world().get::<Checked>(p.header).is_some(), "unchanged");
    assert_eq!(display(&app, p.body), Display::Flex);
}

#[test]
fn with_self_update_the_body_hides_and_shows() {
    let mut app = app(true);
    let p = spawn(&mut app, true);
    app.world_mut().trigger(ToggleChecked { entity: p.header });
    app.update();
    assert_eq!(display(&app, p.body), Display::None);
    assert_eq!(expanded_a11y(&app, p.header), Some(false));
    app.world_mut().trigger(ToggleChecked { entity: p.header });
    app.update();
    assert_eq!(display(&app, p.body), Display::Flex);
}

#[test]
fn the_app_can_decline_the_proposal() {
    let mut app = app(false);
    let p = spawn(&mut app, true);
    app.world_mut().entity_mut(p.header).observe(
        |on: On<ValueChange<bool>>, mut commands: Commands| {
            // The app confirms only a request to expand.
            if on.value {
                commands.entity(on.source).insert(Checked);
            }
        },
    );
    app.world_mut().trigger(ToggleChecked { entity: p.header });
    app.update();
    assert_eq!(display(&app, p.body), Display::Flex, "declined");
}

#[test]
fn the_header_is_a_focusable_button_not_a_checkbox_to_assistive_tech() {
    let mut app = app(false);
    let p = spawn(&mut app, false);
    let node = &app.world().get::<AccessibilityNode>(p.header).unwrap().0;
    assert_eq!(node.role(), Role::Button);
    assert!(app.world().get::<TabIndex>(p.header).is_some());
    assert!(app.world().get::<Checkbox>(p.header).is_some());
}

#[test]
fn a_body_keeps_its_contents_across_a_collapse() {
    let mut app = app(false);
    let p = spawn(&mut app, true);
    let content = app
        .world_mut()
        .spawn((Node::default(), ChildOf(p.body)))
        .id();
    app.world_mut().entity_mut(p.header).remove::<Checked>();
    app.update();
    app.world_mut().entity_mut(p.header).insert(Checked);
    app.update();
    assert_eq!(app.world().get::<ChildOf>(content).unwrap().0, p.body);
    let _ = p.card;
}
