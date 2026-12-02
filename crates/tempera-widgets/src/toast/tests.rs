//! Run with no theme plugin: behaviour alone.

use super::*;

#[derive(Resource, Default)]
struct Expired(Vec<Entity>);

#[derive(Resource, Default)]
struct Dismissed(Vec<(Entity, ToastDismissReason)>);

/// `Time` is inserted directly rather than via `TimePlugin`: the plugin
/// overwrites the generic clock from `Time<Virtual>` each frame, which clobbers
/// a manual `advance_by`.
fn app() -> App {
    let mut app = App::new();
    app.init_resource::<Time>()
        .init_resource::<Expired>()
        .init_resource::<Dismissed>()
        .add_plugins(ToastBehaviorPlugin)
        .add_observer(|on: On<ToastExpired>, mut e: ResMut<Expired>| e.0.push(on.entity))
        .add_observer(|on: On<ToastDismissed>, mut d: ResMut<Dismissed>| {
            d.0.push((on.entity, on.reason));
        });
    app
}

fn with_self_update() -> App {
    let mut app = app();
    app.add_observer(toast_self_update)
        .add_observer(toast_dismiss_self_update);
    app
}

fn advance(app: &mut App, secs: f32) {
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(secs));
    app.update();
}

fn alive(app: &App, toast: Entity) -> bool {
    app.world().get_entity(toast).is_ok()
}

fn state_of(app: &App, toast: Entity) -> Option<ToastState> {
    app.world().get::<ToastState>(toast).copied()
}

fn message_of(app: &App, toast: Entity) -> Option<String> {
    app.world().get::<ToastMessage>(toast).map(|m| m.0.clone())
}

fn tracked(app: &mut App, op_id: &str) -> Option<Entity> {
    app.world_mut()
        .query_filtered::<(Entity, &ProgressToast), With<Toast>>()
        .iter(app.world())
        .find(|(_, id)| id.0 == op_id)
        .map(|(e, _)| e)
}

fn toast_count(app: &mut App) -> usize {
    app.world_mut()
        .query_filtered::<(), With<Toast>>()
        .iter(app.world())
        .count()
}

fn spawn_timed(app: &mut App, secs: u64) -> Entity {
    let mut commands = app.world_mut().commands();
    ToastSpec::new("Saved")
        .duration(Duration::from_secs(secs))
        .spawn(&mut commands)
}

#[test]
fn an_expired_toast_emits_and_is_not_despawned() {
    let mut app = app();
    let toast = spawn_timed(&mut app, 2);
    app.update();
    assert!(app.world().resource::<Expired>().0.is_empty(), "not yet");

    advance(&mut app, 3.0);
    assert_eq!(app.world().resource::<Expired>().0, [toast]);
    assert!(
        alive(&app, toast),
        "no self-update: the app decides what happens"
    );

    advance(&mut app, 3.0);
    assert_eq!(
        app.world().resource::<Expired>().0.len(),
        1,
        "announced once"
    );
}

#[test]
fn self_update_despawns_an_expired_toast() {
    let mut app = with_self_update();
    let toast = spawn_timed(&mut app, 2);
    app.update();
    assert!(alive(&app, toast), "still on screen at t=0");
    advance(&mut app, 3.0);
    assert_eq!(app.world().resource::<Expired>().0, [toast]);
    assert!(!alive(&app, toast), "gone after its duration");
}

#[test]
fn work_in_flight_outlives_its_duration() {
    let mut app = with_self_update();
    app.world_mut().commands().queue(|world: &mut World| {
        progress(&mut world.commands(), "export", "Exporting", Some(0.5));
    });
    app.update();
    let toast = tracked(&mut app, "export").expect("created");
    advance(&mut app, 60.0);
    assert!(alive(&app, toast), "a toast tracking work must not expire");
    assert!(app.world().resource::<Expired>().0.is_empty());
}

#[test]
fn a_finished_toast_gets_its_full_time_on_screen() {
    // `Done` re-stamps the clock: the countdown runs from completion, not from
    // first appearance a minute earlier.
    let mut app = with_self_update();
    app.world_mut().commands().queue(|world: &mut World| {
        progress(&mut world.commands(), "export", "Exporting", Some(0.1));
    });
    app.update();
    let toast = tracked(&mut app, "export").expect("created");
    advance(&mut app, 60.0);
    assert!(alive(&app, toast));

    app.world_mut().commands().queue(|world: &mut World| {
        complete(&mut world.commands(), "export", "Exported", true);
    });
    app.update();
    advance(&mut app, 1.0);
    assert!(alive(&app, toast), "the countdown restarted at completion");
    advance(&mut app, 5.0);
    assert!(!alive(&app, toast), "and then expires normally");
}

#[test]
fn the_stack_orders_oldest_first_and_counts_from_the_newest() {
    let mut app = app();
    let a = spawn_timed(&mut app, 60);
    advance(&mut app, 1.0);
    let b = spawn_timed(&mut app, 60);
    advance(&mut app, 1.0);
    let c = spawn_timed(&mut app, 60);
    advance(&mut app, 1.0);

    let stack = app.world().resource::<ToastStack>();
    assert_eq!(stack.order, [a, b, c]);
    assert_eq!(stack.index_from_newest(c), Some(0));
    assert_eq!(stack.index_from_newest(a), Some(2));
    assert_eq!(stack.newer_than(a).collect::<Vec<_>>(), [c, b]);
    assert_eq!(stack.newer_than(c).count(), 0);
}

#[test]
fn the_oldest_past_the_cap_is_dismissed_and_not_despawned() {
    let mut app = app();
    app.world_mut().resource_mut::<ToastStack>().max = 2;
    let a = spawn_timed(&mut app, 60);
    advance(&mut app, 1.0);
    let b = spawn_timed(&mut app, 60);
    advance(&mut app, 1.0);
    assert!(app.world().resource::<Dismissed>().0.is_empty());
    let c = spawn_timed(&mut app, 60);
    advance(&mut app, 1.0);

    assert_eq!(
        app.world().resource::<Dismissed>().0,
        [(a, ToastDismissReason::Evicted)]
    );
    assert!(alive(&app, a) && alive(&app, b) && alive(&app, c));
    advance(&mut app, 1.0);
    assert_eq!(
        app.world().resource::<Dismissed>().0.len(),
        1,
        "announced once"
    );
}

#[test]
fn an_expired_lingering_toast_does_not_count_toward_the_cap() {
    let mut app = app();
    app.world_mut().resource_mut::<ToastStack>().max = 2;
    let a = spawn_timed(&mut app, 60);
    advance(&mut app, 1.0);
    let b = spawn_timed(&mut app, 1);
    advance(&mut app, 0.1);
    advance(&mut app, 2.0);
    assert!(
        app.world().get::<ToastEnded>(b).is_some(),
        "b expired and lingers (no self-update here)"
    );
    let c = spawn_timed(&mut app, 60);
    advance(&mut app, 1.0);

    assert!(
        app.world().resource::<Dismissed>().0.is_empty(),
        "a live toast was evicted to make room counted against an ended one: {:?}",
        app.world().resource::<Dismissed>().0
    );
    assert!(app.world().get::<ToastEnded>(a).is_none());
    assert!(alive(&app, c));
}

#[test]
fn self_update_despawns_the_evicted_toast() {
    let mut app = with_self_update();
    app.world_mut().resource_mut::<ToastStack>().max = 2;
    let a = spawn_timed(&mut app, 60);
    advance(&mut app, 1.0);
    let b = spawn_timed(&mut app, 60);
    advance(&mut app, 1.0);
    let c = spawn_timed(&mut app, 60);
    advance(&mut app, 1.0);
    assert!(!alive(&app, a));
    assert!(alive(&app, b) && alive(&app, c));
    advance(&mut app, 0.1);
    assert_eq!(app.world().resource::<ToastStack>().order, [b, c]);
}

#[test]
fn the_close_button_proposes_a_dismissal() {
    let mut app = app();
    let toast = spawn_timed(&mut app, 60);
    let wrapper = app.world_mut().spawn(ChildOf(toast)).id();
    let close = app.world_mut().spawn((ToastClose, ChildOf(wrapper))).id();
    app.update();

    app.world_mut().trigger(Activate { entity: close });
    app.update();
    assert_eq!(
        app.world().resource::<Dismissed>().0,
        [(toast, ToastDismissReason::Closed)]
    );
    assert!(alive(&app, toast), "no self-update: it stays");

    app.world_mut().trigger(Activate { entity: close });
    assert_eq!(app.world().resource::<Dismissed>().0.len(), 1, "once");
}

#[test]
fn the_close_button_of_an_expired_toast_is_inert() {
    let mut app = app();
    let toast = spawn_timed(&mut app, 1);
    let close = app.world_mut().spawn((ToastClose, ChildOf(toast))).id();
    advance(&mut app, 0.1);
    advance(&mut app, 2.0);
    assert_eq!(app.world().resource::<Expired>().0, [toast]);

    app.world_mut().trigger(Activate { entity: close });
    app.update();
    assert!(
        app.world().resource::<Dismissed>().0.is_empty(),
        "the end was announced once, as an expiry"
    );
}

#[test]
fn self_update_despawns_a_closed_toast() {
    let mut app = with_self_update();
    let toast = spawn_timed(&mut app, 60);
    let close = app.world_mut().spawn((ToastClose, ChildOf(toast))).id();
    app.update();
    app.world_mut().trigger(Activate { entity: close });
    app.update();
    assert!(!alive(&app, toast));
}

#[test]
fn a_toast_that_is_not_dismissible_ignores_its_close_button() {
    let mut app = app();
    let toast = {
        let mut commands = app.world_mut().commands();
        ToastSpec::new("Stay")
            .dismissible(false)
            .spawn(&mut commands)
    };
    let close = app.world_mut().spawn((ToastClose, ChildOf(toast))).id();
    app.update();
    app.world_mut().trigger(Activate { entity: close });
    app.update();
    assert!(app.world().resource::<Dismissed>().0.is_empty());
}

#[test]
fn error_toasts_are_alerts_and_the_rest_are_status() {
    let mut app = app();
    let (plain, error) = {
        let mut commands = app.world_mut().commands();
        (
            ToastSpec::new("Saved")
                .title("Project")
                .spawn(&mut commands),
            spawn_error(&mut commands, "Save failed"),
        )
    };
    app.update();
    let node = |app: &App, e: Entity| app.world().get::<AccessibilityNode>(e).unwrap().0.clone();
    let (p, e) = (node(&app, plain), node(&app, error));
    assert_eq!(p.role(), Role::Status);
    assert_eq!(p.live(), Some(Live::Polite));
    assert_eq!(p.label(), Some("Project: Saved"));
    assert_eq!(e.role(), Role::Alert);
    assert_eq!(e.live(), Some(Live::Assertive));
    assert_eq!(e.label(), Some("Save failed"));
}

#[test]
fn completing_with_failure_turns_the_toast_into_an_alert() {
    let mut app = app();
    app.world_mut().commands().queue(|world: &mut World| {
        progress(&mut world.commands(), "export", "Exporting", Some(0.5));
    });
    app.update();
    let toast = tracked(&mut app, "export").unwrap();
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(toast)
            .unwrap()
            .0
            .role(),
        Role::Status
    );
    app.world_mut().commands().queue(|world: &mut World| {
        complete(&mut world.commands(), "export", "Export failed", false);
    });
    app.update();
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(toast)
            .unwrap()
            .0
            .role(),
        Role::Alert
    );
}

#[test]
fn a_plain_toast_counts_down() {
    let mut app = app();
    let toast = spawn_timed(&mut app, 4);
    app.update();
    assert_eq!(state_of(&app, toast), Some(ToastState::Timed));
}

#[test]
fn reporting_progress_creates_one_toast_and_then_reuses_it() {
    let mut app = app();
    app.world_mut().commands().queue(|world: &mut World| {
        progress(&mut world.commands(), "export", "Starting…", Some(0.0));
    });
    app.update();
    assert_eq!(toast_count(&mut app), 1);
    let first = tracked(&mut app, "export").expect("created on first report");

    app.world_mut().commands().queue(|world: &mut World| {
        progress(&mut world.commands(), "export", "Halfway", Some(0.5));
    });
    app.update();

    assert_eq!(toast_count(&mut app), 1, "a second report must not spawn");
    assert_eq!(tracked(&mut app, "export"), Some(first), "same entity");
    assert_eq!(message_of(&app, first).as_deref(), Some("Halfway"));
    assert_eq!(
        state_of(&app, first),
        Some(ToastState::Working {
            progress: Some(0.5)
        })
    );
}

#[test]
fn two_operations_get_two_toasts() {
    let mut app = app();
    app.world_mut().commands().queue(|world: &mut World| {
        let mut commands = world.commands();
        progress(&mut commands, "export", "Exporting", Some(0.1));
        progress(&mut commands, "import", "Importing", Some(0.2));
    });
    app.update();
    assert_eq!(toast_count(&mut app), 2);
    assert_ne!(tracked(&mut app, "export"), tracked(&mut app, "import"));
}

#[test]
fn work_in_flight_holds_the_toast_open() {
    assert!(
        ToastState::Working {
            progress: Some(0.5)
        }
        .holds_open()
    );
    assert!(ToastState::Working { progress: None }.holds_open());
    assert!(!ToastState::Timed.holds_open());
    assert!(!ToastState::Done.holds_open());
}

#[test]
fn indeterminate_work_has_no_fraction_but_still_holds_open() {
    let state = ToastState::Working { progress: None };
    assert_eq!(state.progress(), None);
    assert!(state.holds_open());
    assert_eq!(ToastState::Timed.progress(), None);
    assert_eq!(ToastState::Done.progress(), None);
}

#[test]
fn completing_marks_it_done_and_releases_the_id() {
    let mut app = app();
    app.world_mut().commands().queue(|world: &mut World| {
        progress(&mut world.commands(), "export", "Exporting", Some(0.9));
    });
    app.update();
    let toast = tracked(&mut app, "export").expect("created");
    app.world_mut().commands().queue(|world: &mut World| {
        complete(&mut world.commands(), "export", "Exported", true);
    });
    app.update();

    assert_eq!(state_of(&app, toast), Some(ToastState::Done));
    assert_eq!(message_of(&app, toast).as_deref(), Some("Exported"));
    assert!(!app.world().entity(toast).contains::<ProgressToast>());
}

#[test]
fn a_failed_completion_turns_destructive() {
    let mut app = app();
    app.world_mut().commands().queue(|world: &mut World| {
        progress(&mut world.commands(), "export", "Exporting", Some(0.5));
    });
    app.update();
    let toast = tracked(&mut app, "export").expect("created");
    app.world_mut().commands().queue(|world: &mut World| {
        complete(&mut world.commands(), "export", "Export failed", false);
    });
    app.update();
    assert_eq!(
        app.world().get::<ToastVariant>(toast).copied(),
        Some(ToastVariant::Destructive)
    );
}

#[test]
fn completing_an_operation_with_no_toast_still_says_something() {
    let mut app = app();
    app.world_mut().commands().queue(|world: &mut World| {
        complete(&mut world.commands(), "never-started", "Done anyway", true);
    });
    app.update();
    assert_eq!(toast_count(&mut app), 1);
}

#[test]
fn a_released_id_can_be_reused_by_later_work() {
    let mut app = app();
    app.world_mut().commands().queue(|world: &mut World| {
        progress(&mut world.commands(), "export", "First run", Some(0.5));
    });
    app.update();
    let first = tracked(&mut app, "export").expect("created");
    app.world_mut().commands().queue(|world: &mut World| {
        complete(&mut world.commands(), "export", "First done", true);
    });
    app.update();
    app.world_mut().commands().queue(|world: &mut World| {
        progress(&mut world.commands(), "export", "Second run", Some(0.1));
    });
    app.update();
    assert_ne!(tracked(&mut app, "export").expect("a fresh toast"), first);
}

#[test]
fn the_builder_still_spells_a_progress_toast() {
    let mut app = app();
    let toast = {
        let mut commands = app.world_mut().commands();
        ToastSpec::new("Rendering")
            .progress(0.25)
            .duration(Duration::from_secs(9))
            .spawn(&mut commands)
    };
    app.update();
    assert_eq!(
        state_of(&app, toast),
        Some(ToastState::Working {
            progress: Some(0.25)
        })
    );
}
