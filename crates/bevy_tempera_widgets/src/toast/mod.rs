//! Toast behaviour: state, lifetime, queue order and the end-of-life events.
//!
//! A toast is an entity carrying [`Toast`] and its data ([`ToastMessage`],
//! [`ToastVariant`], [`ToastState`], …). Spawn one with [`spawn`],
//! [`spawn_error`], [`ToastSpec`] or, for long-running work, [`progress`] and
//! [`complete`]. The styled layer gives the entity a body; this module owns
//! what a toast *does*:
//!
//! - **Lifetime.** [`ToastCreated`] is stamped the first frame a toast is
//!   seen, and again when work finishes ([`ToastState::Done`]), so a message
//!   that lands after a long job gets its full [`ToastDuration`]. Work in
//!   flight ([`ToastState::Working`]) never expires.
//! - **Order and cap.** [`ToastStack`] lists every toast oldest first and holds
//!   the cap, [`ToastStack::max`]. A toast pushed past the cap is evicted.
//! - **Accessibility.** An error toast is an `Alert` (assertive live region);
//!   every other toast is a `Status` (polite).
//!
//! # Widgets propose, the app decides
//!
//! A toast whose time is up does **not** go away by itself. It fires
//! [`ToastExpired`] on its entity once, and stays. A toast that is closed
//! explicitly (the close button, [`ToastClose`]) fires [`ToastDismissed`]; so
//! does one evicted by the cap. The app decides what happens:
//!
//! ```ignore
//! // The app removes it, after a fade-out of its own.
//! app.add_observer(|on: On<ToastExpired>, mut commands: Commands| {
//!     commands.entity(on.entity).despawn();
//! });
//! ```
//!
//! or opts in to [`toast_self_update`] and [`toast_dismiss_self_update`] (both
//! registered by `TemperaSelfUpdatePlugin` in the `bevy_tempera` crate), which
//! despawn the toast on either event.
//!
//! Nothing here has a colour, a size or a position.

use std::time::Duration;

use accesskit::{Live, Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::reflect::Reflect;
use bevy::ui_widgets::{Activate, Button};

mod spec;
#[cfg(test)]
mod tests;

pub use spec::{ToastSpec, complete, progress, spawn, spawn_error};

/// Marker on a toast entity. Carry alongside [`ToastVariant`], [`ToastMessage`]
/// and the rest; the ones with a sensible default are required.
///
/// An `Alert` or `Status` for assistive technology, by [`ToastVariant`].
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
#[require(
    ToastVariant,
    ToastMessage,
    ToastDuration,
    ToastState,
    AccessibilityNode(AccessNode::new(Role::Status))
)]
pub struct Toast;

/// Variant of a toast. The styled layer picks the accent from it; here it
/// decides the accessible role (error toasts are alerts).
#[derive(Component, Reflect, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[reflect(Component, Default)]
#[component(immutable)]
pub enum ToastVariant {
    /// A neutral message.
    #[default]
    Default,
    /// An error; announced as an alert.
    Destructive,
}

/// Optional title shown above the message.
#[derive(Component, Reflect, Clone, Debug, Default)]
#[reflect(Component, Default)]
pub struct ToastTitle(pub String);

/// Body text. Mutate in place; the styled layer follows.
#[derive(Component, Reflect, Clone, Debug, Default)]
#[reflect(Component, Default)]
pub struct ToastMessage(pub String);

/// Timestamp (seconds on the generic clock) written the first frame the toast
/// is seen, and again when work finishes. The countdown runs from it.
#[derive(Component, Reflect, Clone, Copy, Debug)]
#[reflect(Component)]
pub struct ToastCreated(pub f32);

/// How long a [`ToastState::Timed`] or [`ToastState::Done`] toast lasts before
/// it expires. Ignored while work is in flight.
#[derive(Component, Reflect, Clone, Copy, Debug)]
#[reflect(Component, Default)]
#[component(immutable)]
pub struct ToastDuration(pub Duration);

impl Default for ToastDuration {
    fn default() -> Self {
        Self(Duration::from_secs_f32(4.0))
    }
}

/// Where a toast is in its life.
///
/// The toast owns this. A caller reports facts — "this job is 40% done", "it
/// finished" — and the toast decides what that means for its own bar and its
/// own lifetime.
///
/// # Why a named state and not a present-or-absent component
///
/// This replaces `ToastExternalProgress(f32)`, which carried *two* meanings on
/// one component: the fraction to draw, and "do not expire". Three things
/// followed from that conflation, and all three are fixed here:
///
/// - **Progress with a timeout was unrepresentable** — any fraction at all
///   suppressed the countdown.
/// - **Indeterminate work was unrepresentable** — holding a toast open with no
///   percentage meant inventing a fake number.
/// - **Finishing resumed a stale countdown.** Completion removed the component,
///   and the timer then ran from [`ToastCreated`] — first appearance, possibly
///   minutes earlier — so a long job's success message could vanish on the
///   frame it appeared. [`Done`](Self::Done) re-stamps the clock instead.
#[derive(Component, Reflect, Clone, Copy, Debug, Default, PartialEq)]
#[reflect(Component, Default)]
#[component(immutable)]
pub enum ToastState {
    /// Counting down to expiry, over [`ToastDuration`] from [`ToastCreated`].
    /// The progress bar, if shown, tracks the countdown.
    #[default]
    Timed,
    /// Tracking work that has not finished. Never expires.
    ///
    /// `None` is indeterminate: the bar renders with nothing to say about how
    /// far along it is.
    Working {
        /// How far along the work is, `0.0..=1.0`; `None` if unknown.
        progress: Option<f32>,
    },
    /// The work finished; the toast is now an ordinary timed message.
    ///
    /// Distinct from [`Timed`](Self::Timed) so the tick can tell "never tracked
    /// anything" from "just stopped tracking" — the latter needs its countdown
    /// restarted, and the former must not have it reset from under it.
    Done,
}

impl ToastState {
    /// Whether this state suppresses the countdown.
    pub fn holds_open(self) -> bool {
        matches!(self, ToastState::Working { .. })
    }

    /// The fraction to draw, if the state has one of its own.
    ///
    /// `Timed` and `Done` answer `None` — their bar tracks the countdown.
    /// `Working` with no progress also answers `None` and means something
    /// different: nothing is known. [`Self::holds_open`] tells the two apart.
    pub fn progress(self) -> Option<f32> {
        match self {
            ToastState::Working { progress } => progress,
            ToastState::Timed | ToastState::Done => None,
        }
    }
}

/// Correlates a toast with a long-running operation, so an update can find it.
///
/// The id is one the caller already has — a job id, a download id. [`progress`]
/// creates the toast on first sight of an id and updates that same entity
/// afterwards, so a caller never holds an `Entity` across frames. [`complete`]
/// removes it, freeing the id for reuse.
#[derive(Component, Reflect, Clone, Debug, Default, PartialEq, Eq)]
#[reflect(Component, Default)]
pub struct ProgressToast(pub String);

/// Marker requesting the progress bar be rendered. Toasts in
/// [`ToastState::Working`] behave as if this were present.
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
pub struct ToastShowProgress;

/// Marker: the toast can be dismissed explicitly (its [`ToastClose`] button
/// proposes [`ToastDismissed`]).
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
pub struct ToastDismissible;

/// Present on a toast whose end has been announced ([`ToastExpired`] or
/// [`ToastDismissed`] fired). It keeps the announcement to once, whether or not
/// the app removes the toast.
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
pub struct ToastEnded;

/// The toast's close button: a descendant of its [`Toast`], found through the
/// hierarchy. A Bevy `Button`: activating it proposes [`ToastDismissed`] for
/// the toast when that toast is [`ToastDismissible`].
///
/// A toast whose end has already been announced ([`ToastEnded`]: it expired and
/// the app has kept it on screen, or it was dismissed or evicted) ignores the
/// button. Each toast announces its end once, and the app that received
/// [`ToastExpired`] is the one deciding what happens to it, so a second event
/// from the button would contradict that. An app that keeps expired toasts
/// visible and wants them closable removes them itself in its `ToastExpired`
/// handler or from its own close handling.
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
#[require(Button, TabIndex(0), AccessibilityNode(close_node()))]
pub struct ToastClose;

fn close_node() -> AccessNode {
    let mut node = AccessNode::new(Role::Button);
    node.set_label("Dismiss");
    node
}

/// Fired once on a toast whose countdown has run out. The toast is **not**
/// removed; the app decides (see the [module docs](self)).
#[derive(EntityEvent, Reflect, Clone, Debug)]
#[reflect(Event)]
pub struct ToastExpired {
    /// The toast whose countdown ran out.
    #[event_target]
    pub entity: Entity,
}

/// Why a toast is being dismissed.
#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastDismissReason {
    /// The user closed it ([`ToastClose`]).
    Closed,
    /// The stack was over [`ToastStack::max`] and this was the oldest.
    Evicted,
}

/// Fired once on a toast that is being dismissed: by its close button, or
/// because the stack is over its cap. The toast is **not** removed; the app
/// decides (see the [module docs](self)).
#[derive(EntityEvent, Reflect, Clone, Debug)]
#[reflect(Event)]
pub struct ToastDismissed {
    /// The toast being dismissed.
    #[event_target]
    pub entity: Entity,
    /// Why it is being dismissed.
    pub reason: ToastDismissReason,
}

/// The queue: every toast, oldest first, and the cap.
///
/// `order` is rebuilt every frame by [`ToastSystems::Order`]; the newest toast
/// is last. The styled layer reads it to stack the newest nearest the corner.
#[derive(Resource, Reflect, Clone, Debug)]
#[reflect(Resource, Default)]
pub struct ToastStack {
    /// The most toasts the stack holds. The oldest beyond it get
    /// [`ToastDismissed`] with [`ToastDismissReason::Evicted`].
    pub max: usize,
    /// Every toast, oldest first.
    pub order: Vec<Entity>,
}

impl Default for ToastStack {
    fn default() -> Self {
        Self {
            max: 5,
            order: Vec::new(),
        }
    }
}

impl ToastStack {
    /// How many toasts are newer than `toast`: 0 for the newest. `None` if it
    /// is not in the stack.
    pub fn index_from_newest(&self, toast: Entity) -> Option<usize> {
        self.order
            .iter()
            .rposition(|e| *e == toast)
            .map(|pos| self.order.len() - 1 - pos)
    }

    /// The toasts newer than `toast`, newest first.
    pub fn newer_than(&self, toast: Entity) -> impl Iterator<Item = Entity> + '_ {
        let from = self
            .order
            .iter()
            .rposition(|e| *e == toast)
            .map_or(self.order.len(), |pos| pos + 1);
        self.order[from..].iter().rev().copied()
    }
}

/// System sets of the toast behaviour, in order.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToastSystems {
    /// Stamp [`ToastCreated`], decide expiry, fire [`ToastExpired`].
    Lifetime,
    /// Rebuild [`ToastStack::order`], evict past the cap, sync accessibility.
    Order,
}

/// Registers the toast behaviour: [`ToastStack`], the lifetime and ordering
/// systems and the close button.
#[derive(Default)]
pub struct ToastBehaviorPlugin;

impl Plugin for ToastBehaviorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ToastStack>()
            .register_type::<Toast>()
            .register_type::<ToastVariant>()
            .register_type::<ToastTitle>()
            .register_type::<ToastMessage>()
            .register_type::<ToastCreated>()
            .register_type::<ToastDuration>()
            .register_type::<ToastState>()
            .register_type::<ProgressToast>()
            .register_type::<ToastShowProgress>()
            .register_type::<ToastDismissible>()
            .register_type::<ToastEnded>()
            .register_type::<ToastClose>()
            .register_type::<ToastDismissReason>()
            .register_type::<ToastStack>()
            .add_observer(on_close_activate)
            .configure_sets(
                Update,
                (ToastSystems::Lifetime, ToastSystems::Order).chain(),
            )
            .add_systems(
                Update,
                (
                    tick_lifetimes.in_set(ToastSystems::Lifetime),
                    (order_and_evict, sync_accessibility)
                        .chain()
                        .in_set(ToastSystems::Order),
                ),
            );
    }
}

/// Stamp creation time on first sight, restart the clock the frame work
/// finishes, and announce expiry once.
fn tick_lifetimes(
    time: Res<Time>,
    mut commands: Commands,
    mut toasts: Query<
        (
            Entity,
            Option<&mut ToastCreated>,
            &ToastDuration,
            &ToastState,
            Has<ToastEnded>,
        ),
        With<Toast>,
    >,
    // `Done` restarts the countdown, which means re-stamping `ToastCreated`
    // exactly once — on the frame the state changed, not every frame after.
    changed_state: Query<(), Changed<ToastState>>,
) {
    let now = time.elapsed_secs();
    for (entity, created, duration, state, ended) in &mut toasts {
        let restart = *state == ToastState::Done && changed_state.contains(entity);
        let created_at = match created {
            Some(mut c) if restart => {
                c.0 = now;
                now
            }
            Some(c) => c.0,
            None => {
                commands.entity(entity).insert(ToastCreated(now));
                now
            }
        };
        if restart && ended {
            commands.entity(entity).remove::<ToastEnded>();
            continue;
        }
        if ended || state.holds_open() {
            continue;
        }
        if now - created_at >= duration.0.as_secs_f32() {
            commands.entity(entity).insert(ToastEnded);
            commands.trigger(ToastExpired { entity });
        }
    }
}

/// Rebuild [`ToastStack::order`] (oldest first) and evict the oldest toasts
/// past [`ToastStack::max`].
fn order_and_evict(
    time: Res<Time>,
    mut stack: ResMut<ToastStack>,
    toasts: Query<(Entity, Option<&ToastCreated>, Has<ToastEnded>), With<Toast>>,
    mut commands: Commands,
) {
    let now = time.elapsed_secs();
    // A toast not yet stamped (its first frame) counts as created now, so it
    // joins the stack on the frame it appears.
    let mut entries: Vec<(Entity, f32, bool)> = toasts
        .iter()
        .map(|(e, created, ended)| (e, created.map_or(now, |c| c.0), ended))
        .collect();
    entries.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));

    // Only live toasts count toward `max` and only they can be evicted: an
    // ended toast is just lingering for its exit animation, and counting it
    // would push a live, older toast out for no visible reason.
    let live = entries.iter().filter(|e| !e.2).count();
    let excess = live.saturating_sub(stack.max);
    for (entity, _, _) in entries.iter().filter(|e| !e.2).take(excess) {
        commands.entity(*entity).insert(ToastEnded);
        commands.trigger(ToastDismissed {
            entity: *entity,
            reason: ToastDismissReason::Evicted,
        });
    }

    let order: Vec<Entity> = entries.into_iter().map(|(e, _, _)| e).collect();
    if stack.order != order {
        stack.order = order;
    }
}

/// An error toast is an `Alert` in an assertive live region; any other is a
/// `Status` in a polite one. The label is the title and the message.
fn sync_accessibility(
    mut toasts: Query<
        (
            &ToastVariant,
            &ToastMessage,
            Option<&ToastTitle>,
            &mut AccessibilityNode,
        ),
        With<Toast>,
    >,
) {
    for (variant, message, title, mut node) in &mut toasts {
        let (role, live) = match variant {
            ToastVariant::Destructive => (Role::Alert, Live::Assertive),
            ToastVariant::Default => (Role::Status, Live::Polite),
        };
        let label = match title {
            Some(t) if !t.0.is_empty() => format!("{}: {}", t.0, message.0),
            _ => message.0.clone(),
        };
        if node.0.role() != role {
            node.0.set_role(role);
        }
        if node.0.live() != Some(live) {
            node.0.set_live(live);
        }
        if node.0.label() != Some(label.as_str()) {
            node.0.set_label(label);
        }
    }
}

/// The close button proposes [`ToastDismissed`].
fn on_close_activate(
    on: On<Activate>,
    closes: Query<(), With<ToastClose>>,
    parents: Query<&ChildOf>,
    toasts: Query<Has<ToastEnded>, (With<Toast>, With<ToastDismissible>)>,
    mut commands: Commands,
) {
    if !closes.contains(on.entity) {
        return;
    }
    let Some((toast, ended)) = parents
        .iter_ancestors(on.entity)
        .find_map(|e| toasts.get(e).ok().map(|ended| (e, ended)))
    else {
        return;
    };
    // The end was announced already (see `ToastClose`): stay inert.
    if ended {
        return;
    }
    commands.entity(toast).insert(ToastEnded);
    commands.trigger(ToastDismissed {
        entity: toast,
        reason: ToastDismissReason::Closed,
    });
}

/// Opt-in observer: despawn a toast whose time ran out ([`ToastExpired`]).
///
/// Not registered by tempera on its own; add it with
/// `app.add_observer(toast_self_update)` or through `TemperaSelfUpdatePlugin`.
/// Without it (or an observer of your own) an expired toast stays.
pub fn toast_self_update(on: On<ToastExpired>, mut commands: Commands) {
    commands.entity(on.entity).try_despawn();
}

/// Opt-in observer: despawn a toast that was dismissed ([`ToastDismissed`]:
/// closed, or evicted by the cap). The pair of [`toast_self_update`].
pub fn toast_dismiss_self_update(on: On<ToastDismissed>, mut commands: Commands) {
    commands.entity(on.entity).try_despawn();
}
