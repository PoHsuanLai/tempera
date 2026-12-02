//! Run with no theme plugin: behaviour alone.

use bevy::input::ButtonState;
use bevy::input_focus::{FocusCause, InputFocusPlugin};
use bevy::window::PrimaryWindow;

use super::*;

#[derive(Resource, Default)]
struct Seen(Vec<(Entity, f32, bool)>);

struct Field {
    root: Entity,
    input: Entity,
    up: Entity,
    down: Entity,
}

fn app(self_update: bool) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::input::InputPlugin)
        .add_plugins(InputFocusPlugin)
        .add_plugins(NumberFieldBehaviorPlugin)
        .init_resource::<Seen>()
        .add_observer(|on: On<ValueChange<f32>>, mut seen: ResMut<Seen>| {
            seen.0.push((on.source, on.value, on.is_final));
        });
    if self_update {
        app.add_observer(number_field_self_update);
    }
    app.update();
    app
}

/// 5.0 in 0..=10, step 3.
fn spawn(app: &mut App) -> Field {
    let world = app.world_mut();
    let root = world
        .spawn((
            NumberField,
            NumberFieldValue(5.0),
            NumberFieldRange {
                min: 0.0,
                max: 10.0,
            },
            NumberFieldStep(3.0),
        ))
        .id();
    let down = world
        .spawn((NumberFieldKind::Decrement, ChildOf(root)))
        .id();
    let surround = world.spawn(ChildOf(root)).id();
    let input = world
        .spawn((NumberFieldInput, EditableText::new("5"), ChildOf(surround)))
        .id();
    let up = world
        .spawn((NumberFieldKind::Increment, ChildOf(root)))
        .id();
    app.update();
    Field {
        root,
        input,
        up,
        down,
    }
}

fn value(app: &App, f: &Field) -> f32 {
    app.world().get::<NumberFieldValue>(f.root).unwrap().0
}

fn buffer(app: &App, f: &Field) -> String {
    app.world()
        .get::<EditableText>(f.input)
        .unwrap()
        .value()
        .to_string()
}

fn type_into(app: &mut App, f: &Field, text: &str) {
    app.world_mut()
        .get_mut::<EditableText>(f.input)
        .unwrap()
        .editor_mut()
        .set_text(text);
    app.update();
}

fn seen(app: &App) -> Vec<(Entity, f32, bool)> {
    app.world().resource::<Seen>().0.clone()
}

fn press_enter(app: &mut App, f: &Field) {
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let input = KeyboardInput {
        key_code: KeyCode::Enter,
        logical_key: Key::Enter,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window,
    };
    app.world_mut()
        .trigger(FocusedInput::new(f.input, input, window));
    app.update();
}

#[test]
fn a_stepper_proposes_a_clamped_final_value_and_does_not_apply_it() {
    let mut app = app(false);
    let f = spawn(&mut app);
    app.world_mut().trigger(Activate { entity: f.up });
    app.update();
    assert_eq!(seen(&app), [(f.root, 8.0, true)]);
    assert_eq!(value(&app, &f), 5.0, "no self-update: unchanged");

    app.world_mut().trigger(Activate { entity: f.down });
    app.update();
    assert_eq!(seen(&app)[1], (f.root, 2.0, true));
}

#[test]
fn steppers_clamp_to_the_range_and_stop_at_an_edge() {
    let mut app = app(true);
    let f = spawn(&mut app);
    for want in [8.0, 10.0] {
        app.world_mut().trigger(Activate { entity: f.up });
        app.update();
        assert_eq!(value(&app, &f), want);
    }
    let n = seen(&app).len();
    app.world_mut().trigger(Activate { entity: f.up });
    app.update();
    assert_eq!(seen(&app).len(), n, "at the edge nothing is proposed");
    assert_eq!(buffer(&app, &f), "10", "the buffer follows the value");
}

#[test]
fn typing_proposes_non_final_then_enter_commits_and_rolls_back() {
    let mut app = app(false);
    let f = spawn(&mut app);
    type_into(&mut app, &f, "99");
    assert_eq!(seen(&app), [(f.root, 10.0, false)], "clamped, non-final");
    assert_eq!(value(&app, &f), 5.0, "typing never writes the value");
    assert_eq!(buffer(&app, &f), "99");

    press_enter(&mut app, &f);
    assert_eq!(seen(&app)[1], (f.root, 10.0, true), "Enter commits");
    assert_eq!(value(&app, &f), 5.0, "the app did not apply it");
    assert_eq!(buffer(&app, &f), "5", "rolled back to the committed value");
}

#[test]
fn typing_follows_through_with_self_update() {
    let mut app = app(true);
    let f = spawn(&mut app);
    type_into(&mut app, &f, "7");
    assert_eq!(value(&app, &f), 7.0);
    press_enter(&mut app, &f);
    assert_eq!(value(&app, &f), 7.0);
    assert_eq!(buffer(&app, &f), "7");
}

#[test]
fn losing_focus_commits_an_edit() {
    let mut app = app(false);
    let f = spawn(&mut app);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(f.input, FocusCause::Pressed);
    app.update();
    type_into(&mut app, &f, "2");
    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    assert_eq!(seen(&app).last().copied(), Some((f.root, 2.0, true)));
    assert_eq!(buffer(&app, &f), "5");
}

fn focus_input(app: &mut App, f: &Field) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(f.input, FocusCause::Pressed);
    app.update();
}

#[test]
fn focusing_and_blurring_without_an_edit_emits_nothing() {
    let mut app = app(false);
    let f = spawn(&mut app);
    focus_input(&mut app, &f);
    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    assert!(
        seen(&app).is_empty(),
        "no edit, no change: {:?}",
        seen(&app)
    );
}

#[test]
fn enter_then_blur_commits_once() {
    let mut app = app(true);
    let f = spawn(&mut app);
    focus_input(&mut app, &f);
    type_into(&mut app, &f, "7");
    press_enter(&mut app, &f);
    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    let finals = seen(&app).iter().filter(|s| s.2).count();
    assert_eq!(finals, 1, "one edit, one final change: {:?}", seen(&app));
    assert_eq!(value(&app, &f), 7.0);
}

#[test]
fn a_malformed_buffer_rolls_back_without_proposing() {
    let mut app = app(false);
    let f = spawn(&mut app);
    type_into(&mut app, &f, "1.2.3");
    assert_eq!(buffer(&app, &f), "5");
    assert!(seen(&app).is_empty());
}

#[test]
fn precision_formats_the_buffer() {
    let mut app = app(true);
    let f = spawn(&mut app);
    app.world_mut()
        .entity_mut(f.root)
        .insert(NumberFieldPrecision(2));
    app.world_mut()
        .get_mut::<NumberFieldValue>(f.root)
        .unwrap()
        .0 = 1.5;
    app.update();
    assert_eq!(buffer(&app, &f), "1.50");
}

#[test]
fn the_input_only_admits_number_characters() {
    let mut app = app(false);
    let f = spawn(&mut app);
    assert!(app.world().get::<EditableTextFilter>(f.input).is_some());
    for c in "0123456789.-".chars() {
        assert!(number_char(c));
    }
    assert!(!number_char('e') && !number_char('+') && !number_char(' '));
}

#[test]
fn partial_numbers_are_allowed_and_malformed_ones_are_not() {
    for ok in ["", "-", "1", "1.", "-.5", ".", "-1.25", "007"] {
        assert!(is_partial_number(ok), "{ok:?} should be accepted");
    }
    for bad in ["1.2.3", "--5", "5-", "1-2", "a", "1e5", "- 5", "+5"] {
        assert!(!is_partial_number(bad), "{bad:?} should be rejected");
    }
}

#[test]
fn the_spin_button_carries_value_bounds_and_step() {
    let mut app = app(true);
    let f = spawn(&mut app);
    let node = |app: &App| {
        app.world()
            .get::<AccessibilityNode>(f.root)
            .unwrap()
            .0
            .clone()
    };
    let n = node(&app);
    assert_eq!(n.role(), Role::SpinButton);
    assert_eq!(n.numeric_value(), Some(5.0));
    assert_eq!(n.min_numeric_value(), Some(0.0));
    assert_eq!(n.max_numeric_value(), Some(10.0));
    assert_eq!(n.numeric_value_step(), Some(3.0));

    app.world_mut().trigger(Activate { entity: f.up });
    app.update();
    assert_eq!(node(&app).numeric_value(), Some(8.0));
}

#[test]
fn an_unbounded_field_has_no_accessible_bounds() {
    let mut app = app(false);
    let root = app.world_mut().spawn(NumberField).id();
    app.update();
    let n = app
        .world()
        .get::<AccessibilityNode>(root)
        .unwrap()
        .0
        .clone();
    assert_eq!(n.min_numeric_value(), None);
    assert_eq!(n.max_numeric_value(), None);
}
