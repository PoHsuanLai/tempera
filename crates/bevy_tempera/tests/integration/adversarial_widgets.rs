//! Adversarial tests: command palette filtering, toast stack eviction and
//! expiry, switch transitions under rapid toggling.

use std::time::Duration;

use bevy::ecs::system::SystemState;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{Checked, Selected};
use bevy::ui_widgets::ValueChange;
use bevy_tempera::command::{
    CommandActivated, CommandHidden, CommandInput, CommandItem, CommandItemSpec, CommandSection,
    CommandStyle, CommandStylePlugin, spawn_command,
};
use bevy_tempera::switch::{
    Switch, SwitchSize, SwitchStyle, SwitchStylePlugin, SwitchThumb, spawn_switch_sized,
};
use bevy_tempera::toast::{
    Toast, ToastEnded, ToastSpec, ToastStack, ToastState, ToastStylePlugin, toast_self_update,
};

use super::layout_containment::layout_app;
use super::support::host_app;

// ------------------------------- T7 command --------------------------------

#[derive(Resource, Default)]
struct Activated(Vec<String>);

/// The documented filter one-liner from `examples/command.rs` (case-insensitive
/// subsequence; hide what does not match).
fn match_items(
    on: On<ValueChange<String>>,
    items: Query<(Entity, &CommandItem)>,
    mut commands: Commands,
) {
    let q: Vec<char> = on.value.to_lowercase().chars().collect();
    for (entity, item) in &items {
        let mut it = q.iter().peekable();
        for c in item.label.to_lowercase().chars() {
            if it.peek() == Some(&&c) {
                it.next();
            }
        }
        if it.peek().is_none() {
            commands.entity(entity).remove::<CommandHidden>();
        } else {
            commands.entity(entity).insert(CommandHidden);
        }
    }
}

fn palette() -> (App, Entity) {
    let mut app = host_app();
    app.add_plugins(bevy_tempera::theme::TemperaThemePlugin)
        .add_plugins(bevy_tempera::kbd::KbdStylePlugin)
        .add_plugins(CommandStylePlugin);
    app.init_resource::<Activated>()
        .add_observer(|on: On<CommandActivated>, mut log: ResMut<Activated>| {
            log.0.push(on.id.clone())
        })
        .add_observer(match_items);
    let world = app.world_mut();
    let mut state: SystemState<(Commands, CommandStyle)> = SystemState::new(world);
    {
        let (mut commands, style) = state.get(world).unwrap();
        spawn_command(
            &mut commands,
            &style,
            "Search",
            vec![CommandSection::new("Files").items([
                CommandItemSpec::new("a").label("Alpha"),
                CommandItemSpec::new("x").label("Xylo"),
                CommandItemSpec::new("g").label("Gamma"),
            ])],
        );
    }
    state.apply(world);
    for _ in 0..3 {
        app.update();
    }
    let input = app
        .world_mut()
        .query_filtered::<Entity, With<CommandInput>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(input, FocusCause::Navigated);
    (app, input)
}

fn query(app: &mut App, input: Entity, text: &str) {
    app.world_mut().trigger(ValueChange {
        source: input,
        value: text.to_string(),
        is_final: false,
    });
    for _ in 0..3 {
        app.update();
    }
}
fn send(app: &mut App, input: Entity, code: KeyCode, logical: Key, repeat: bool) {
    let window = app.world_mut().spawn(Window::default()).id();
    app.world_mut().trigger(FocusedInput::new(
        input,
        KeyboardInput {
            key_code: code,
            logical_key: logical,
            state: ButtonState::Pressed,
            text: None,
            repeat,
            window,
        },
        window,
    ));
    for _ in 0..3 {
        app.update();
    }
}
fn highlighted(app: &mut App) -> Option<String> {
    app.world_mut()
        .query_filtered::<&CommandItem, With<Selected>>()
        .iter(app.world())
        .next()
        .map(|i| i.label.clone())
}
fn hidden(app: &mut App) -> Vec<String> {
    let mut v: Vec<String> = app
        .world_mut()
        .query_filtered::<&CommandItem, With<CommandHidden>>()
        .iter(app.world())
        .map(|i| i.label.clone())
        .collect();
    v.sort();
    v
}

#[test]
fn t7_filter_hides_nonmatches_navigation_skips_them_and_enter_fires_once() {
    let (mut app, input) = palette();
    assert!(hidden(&mut app).is_empty(), "empty query shows everything");
    query(&mut app, input, "a");
    assert_eq!(hidden(&mut app), vec!["Xylo".to_string()]);
    assert_eq!(highlighted(&mut app).as_deref(), Some("Alpha"));
    send(&mut app, input, KeyCode::ArrowDown, Key::ArrowDown, false);
    assert_eq!(
        highlighted(&mut app).as_deref(),
        Some("Gamma"),
        "ArrowDown skips the hidden Xylo"
    );
    send(&mut app, input, KeyCode::ArrowUp, Key::ArrowUp, false);
    assert_eq!(
        highlighted(&mut app).as_deref(),
        Some("Alpha"),
        "ArrowUp skips the hidden Xylo"
    );
    send(&mut app, input, KeyCode::ArrowDown, Key::ArrowDown, false);

    send(&mut app, input, KeyCode::Enter, Key::Enter, true);
    assert!(
        app.world().resource::<Activated>().0.is_empty(),
        "a held Enter fires nothing"
    );
    send(&mut app, input, KeyCode::Enter, Key::Enter, false);
    assert_eq!(
        app.world().resource::<Activated>().0,
        vec!["g".to_string()],
        "Enter fires once"
    );

    query(&mut app, input, "");
    assert!(
        hidden(&mut app).is_empty(),
        "clearing the query shows all again"
    );
}

#[test]
fn t7_a_query_matching_nothing_survives_arrows_and_enter() {
    let (mut app, input) = palette();
    query(&mut app, input, "zzz");
    assert_eq!(hidden(&mut app).len(), 3);
    send(&mut app, input, KeyCode::ArrowDown, Key::ArrowDown, false);
    send(&mut app, input, KeyCode::ArrowUp, Key::ArrowUp, false);
    send(&mut app, input, KeyCode::Enter, Key::Enter, false);
    assert!(
        app.world().resource::<Activated>().0.is_empty(),
        "nothing visible, nothing activates"
    );
}

// -------------------------------- T9 toast ---------------------------------

fn toast_app() -> App {
    let mut app = layout_app();
    app.add_plugins(bevy::time::TimePlugin)
        .add_plugins(bevy::asset::AssetPlugin::default())
        .add_plugins(bevy::text::TextPlugin)
        .add_plugins(bevy::input::InputPlugin)
        .add_plugins(bevy_tempera::theme::TemperaThemePlugin)
        .add_plugins(ToastStylePlugin)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )));
    app.update();
    app
}
fn live(app: &mut App) -> Vec<Entity> {
    app.world_mut()
        .query_filtered::<Entity, (With<Toast>, Without<ToastEnded>)>()
        .iter(app.world())
        .collect()
}

#[test]
fn t9_the_stack_keeps_max_live_and_evicts_the_oldest() {
    let mut app = toast_app();
    let max = app.world().resource::<ToastStack>().max;
    let mut spawned = vec![];
    for i in 0..max + 3 {
        let mut commands = app.world_mut().commands();
        spawned.push(ToastSpec::new(format!("t{i}")).spawn(&mut commands));
        app.update();
        app.update(); // 200ms of simulated time between toasts
    }
    app.update();
    let mut alive = live(&mut app);
    alive.sort();
    assert_eq!(alive.len(), max, "only `max` toasts are live");
    let mut newest = spawned[3..].to_vec();
    newest.sort();
    assert_eq!(alive, newest, "the three oldest were evicted");
}

#[test]
fn t9_a_working_toast_outlives_expired_ones_and_self_update_despawns_the_expired() {
    let mut app = toast_app();
    app.add_observer(toast_self_update);
    let working = {
        let mut c = app.world_mut().commands();
        ToastSpec::new("job").indeterminate().spawn(&mut c)
    };
    let timed: Vec<Entity> = (0..4)
        .map(|i| {
            let mut c = app.world_mut().commands();
            ToastSpec::new(format!("t{i}"))
                .duration(Duration::from_millis(500))
                .spawn(&mut c)
        })
        .collect();
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(
        *app.world().get::<ToastState>(working).unwrap(),
        ToastState::Working { progress: None }
    );
    for _ in 0..20 {
        app.update(); // 2s of simulated time
    }
    for t in &timed {
        assert!(
            app.world().get_entity(*t).is_err(),
            "the expired toast was despawned"
        );
    }
    assert!(
        app.world().get_entity(working).is_ok(),
        "the Working toast survives"
    );
    assert!(app.world().get::<ToastEnded>(working).is_none());
}

// ------------------------------ T12 transitions ----------------------------

fn switch_app() -> (App, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins(TaskPoolPlugin::default());
    app.init_resource::<Time>()
        .add_plugins(bevy_tempera::theme::TemperaThemePlugin)
        .add_plugins(SwitchStylePlugin);
    let mut state: SystemState<(Commands, SwitchStyle)> = SystemState::new(app.world_mut());
    let sw = {
        let (mut c, style) = state.get(app.world()).unwrap();
        spawn_switch_sized(&mut c, &style, false, SwitchSize::Md)
    };
    state.apply(app.world_mut());
    let thumb = app
        .world()
        .get::<Children>(sw)
        .unwrap()
        .iter()
        .find(|c| app.world().get::<SwitchThumb>(*c).is_some())
        .unwrap();
    app.update();
    (app, sw, thumb)
}
fn left(app: &App, thumb: Entity) -> f32 {
    match app.world().get::<Node>(thumb).unwrap().left {
        Val::Px(v) => v,
        o => panic!("{o:?}"),
    }
}
fn step(app: &mut App, ms: u64) {
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_millis(ms));
    app.update();
}

#[test]
fn t12_five_toggles_in_100ms_end_on_the_final_state_without_jumps() {
    let (mut app, sw, thumb) = switch_app();
    let off = left(&app, thumb);
    // Reference: where a switch born checked rests.
    let (mut ref_app, _ref_sw, ref_thumb) = {
        let (mut a, s, t) = switch_app();
        a.world_mut().entity_mut(s).insert(Checked);
        for _ in 0..60 {
            step(&mut a, 10);
        }
        (a, s, t)
    };
    let on = left(&ref_app, ref_thumb);
    let _ = &mut ref_app;
    let travel = (on - off).abs();
    assert!(travel > 1.0, "premise: the thumb travels ({off} -> {on})");

    let mut samples = vec![(left(&app, thumb), false)];
    let mut checked = false;
    // 25 frames of 4ms = 100ms; toggle at frames 0, 5, 10, 15, 20.
    for frame in 0..25 {
        if frame % 5 == 0 {
            checked = !checked;
            if checked {
                app.world_mut().entity_mut(sw).insert(Checked);
            } else {
                app.world_mut().entity_mut(sw).remove::<Checked>();
            }
        }
        step(&mut app, 4);
        samples.push((left(&app, thumb), checked));
    }
    assert!(checked, "premise: 5 toggles from off end on");
    for w in samples.windows(2) {
        let d = w[1].0 - w[0].0;
        assert!(
            d.abs() <= travel * 0.30,
            "jump of {d}px in one 4ms frame: {samples:?}"
        );
    }
    // Monotonic within each segment: after the first frame of a segment, the
    // thumb never moves against the segment's target direction.
    for (i, w) in samples.windows(2).enumerate() {
        let first_frame_of_segment = i % 5 == 0;
        let d = w[1].0 - w[0].0;
        let want_up = w[1].1 == (on > off);
        if !first_frame_of_segment {
            assert!(
                if want_up { d >= -1e-3 } else { d <= 1e-3 },
                "frame {i}: moved {d} against its target: {samples:?}"
            );
        }
    }
    for _ in 0..40 {
        step(&mut app, 4); // 160ms more
    }
    assert!(
        (left(&app, thumb) - on).abs() < 0.5,
        "settled at {} not {on}",
        left(&app, thumb)
    );
    assert!(app.world().get::<Checked>(sw).is_some());
}

#[test]
fn t12_reduced_motion_makes_the_change_instant() {
    let (mut app, sw, thumb) = switch_app();
    app.insert_resource(bevy_tempera::anim::ReducedMotion(true));
    let off = left(&app, thumb);
    app.world_mut().entity_mut(sw).insert(Checked);
    step(&mut app, 4);
    step(&mut app, 4);
    let on_instant = left(&app, thumb);
    assert!((on_instant - off).abs() > 1.0, "moved at once");
    for _ in 0..60 {
        step(&mut app, 10);
    }
    assert!(
        (left(&app, thumb) - on_instant).abs() < 0.01,
        "already at rest after two frames"
    );
    let _ = Switch;
}
