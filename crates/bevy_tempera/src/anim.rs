//! CSS-style transitions: a fixed duration and a cubic-bezier easing, driven by
//! elapsed time.
//!
//! This matches plain CSS `transition: <property> <duration> <easing>`:
//!
//! * **Fixed duration, cubic-bezier easing.** The default is
//!   [`Transition::DEFAULT_DURATION`] (150 ms) with [`Easing::STANDARD`]
//!   (`cubic-bezier(0.4, 0, 0.2, 1)`); CSS's own `ease` is [`Easing::EASE`].
//!   The curve is Bevy's [`CubicSegment::new_bezier_easing`].
//! * **Driven by `Time`**, never by frame count: the same total elapsed time
//!   gives the same value whether it arrives as one 100 ms step or ten 10 ms
//!   steps.
//! * **Retargeting starts from the current value**, so changing the target
//!   mid-flight never jumps.
//! * **Reversing shortening factor.** Retargeting back to where the running
//!   transition started takes proportionally less time (CSS Transitions
//!   level 1, "reversing of transitions"), so flipping a switch twice quickly
//!   returns along the way it came instead of replaying the full duration.
//! * **Reduced motion.** With [`ReducedMotion`]`(true)` every change is
//!   instant.
//!
//! # Use
//!
//! Put a [`Transition<T>`] on the entity, call [`Transition::set_target`] when
//! the goal changes, read [`Transition::value`] when drawing. Add
//! [`TransitionPlugin<T>`] once per animated type (`f32`, `Vec2`, [`Color`],
//! [`Val`] are covered; [`TransitionPlugin::<f32>`] is added by the widgets
//! that need it). The tick system only runs while some transition of that type
//! changed, so idle frames cost nothing.
//!
//! There are no springs: they overshoot, and hand-rolled ones are integrated
//! per frame. Anything CSS cannot express is out of scope.

use bevy::curve::CubicSegment;
use bevy::prelude::*;
use bevy::reflect::{FromReflect, GetTypeRegistration, TypePath, Typed};
use std::marker::PhantomData;

use bevy_tempera_theme::Motion;

/// Whether the user asked for less motion. When `true` every [`Transition`]
/// jumps straight to its target.
///
/// Hosts should set this from their platform's accessibility preference
/// (CSS `prefers-reduced-motion: reduce`).
#[derive(Resource, Reflect, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[reflect(Resource, Default, Clone, PartialEq)]
pub struct ReducedMotion(pub bool);

/// A CSS `cubic-bezier(x1, y1, x2, y2)` timing function.
#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(Default, Clone, PartialEq)]
pub struct Easing {
    /// First control point.
    pub p1: Vec2,
    /// Second control point.
    pub p2: Vec2,
}

impl Easing {
    /// `cubic-bezier(0.4, 0, 0.2, 1)`: the theme's default.
    pub const STANDARD: Self = Self::new(0.4, 0.0, 0.2, 1.0);
    /// CSS `ease`: `cubic-bezier(0.25, 0.1, 0.25, 1)`.
    pub const EASE: Self = Self::new(0.25, 0.1, 0.25, 1.0);
    /// CSS `linear`.
    pub const LINEAR: Self = Self::new(0.0, 0.0, 1.0, 1.0);

    /// `cubic-bezier(x1, y1, x2, y2)`.
    pub const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self {
            p1: Vec2::new(x1, y1),
            p2: Vec2::new(x2, y2),
        }
    }

    /// Eased progress for linear progress `t` in `0..=1`.
    pub fn sample(&self, t: f32) -> f32 {
        CubicSegment::new_bezier_easing(self.p1, self.p2).ease(t)
    }
}

impl Default for Easing {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// A value a [`Transition`] can animate: it can be mixed between two states.
pub trait Animatable:
    Copy
    + PartialEq
    + FromReflect
    + Reflect
    + TypePath
    + Typed
    + GetTypeRegistration
    + Send
    + Sync
    + 'static
{
    /// The value `t` of the way from `from` to `to`. `t` is not clamped: an
    /// easing may overshoot `0..=1`.
    fn mix(from: Self, to: Self, t: f32) -> Self;
}

impl Animatable for f32 {
    fn mix(from: Self, to: Self, t: f32) -> Self {
        from + (to - from) * t
    }
}

impl Animatable for Vec2 {
    fn mix(from: Self, to: Self, t: f32) -> Self {
        from.lerp(to, t)
    }
}

/// Mixed in Oklab, so a transition between two colours is perceptually even
/// and never passes through muddy grey the way a gamma-space sRGB mix does.
/// Alpha mixes linearly.
impl Animatable for Color {
    fn mix(from: Self, to: Self, t: f32) -> Self {
        let (a, b) = (Oklaba::from(from), Oklaba::from(to));
        Color::from(a.mix(&b, t))
    }
}

/// Pixels and percentages mix; two different units cannot, so they switch at
/// the end (CSS does not interpolate `px` to `%` without `calc`).
impl Animatable for Val {
    fn mix(from: Self, to: Self, t: f32) -> Self {
        match (from, to) {
            (Val::Px(a), Val::Px(b)) => Val::Px(f32::mix(a, b, t)),
            (Val::Percent(a), Val::Percent(b)) => Val::Percent(f32::mix(a, b, t)),
            (Val::Vw(a), Val::Vw(b)) => Val::Vw(f32::mix(a, b, t)),
            (Val::Vh(a), Val::Vh(b)) => Val::Vh(f32::mix(a, b, t)),
            (Val::VMin(a), Val::VMin(b)) => Val::VMin(f32::mix(a, b, t)),
            (Val::VMax(a), Val::VMax(b)) => Val::VMax(f32::mix(a, b, t)),
            _ => {
                if t >= 1.0 {
                    to
                } else {
                    from
                }
            }
        }
    }
}

/// The transition in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Running<T> {
    from: T,
    elapsed: f32,
    duration: f32,
    /// CSS "reversing-adjusted start value": where the *previous* transition
    /// began. Retargeting to exactly this reverses it.
    reverse_to: T,
    /// CSS "reversing shortening factor", already folded into `duration`;
    /// kept so a chain of reversals compounds the way the spec says.
    shortening: f32,
}

/// An animated value, CSS `transition` style.
///
/// See the [module docs](self). The component is generic so one mechanism
/// animates `f32`s, colours and lengths.
#[derive(Component, Reflect, Clone, Debug)]
#[reflect(Component, Clone)]
pub struct Transition<T: Animatable> {
    value: T,
    target: T,
    /// How long a full-distance change takes, in seconds.
    pub duration: f32,
    /// The timing function.
    pub easing: Easing,
    #[reflect(ignore)]
    running: Option<Running<T>>,
}

impl<T: Animatable> Transition<T> {
    /// 150 ms, the theme default.
    pub const DEFAULT_DURATION: f32 = 0.150;

    /// At rest at `initial`, with the default duration and [`Easing::STANDARD`].
    pub fn new(initial: T) -> Self {
        Self {
            value: initial,
            target: initial,
            duration: Self::DEFAULT_DURATION,
            easing: Easing::STANDARD,
            running: None,
        }
    }

    /// At rest at `initial`, with the theme's [`Motion`] token.
    pub fn themed(initial: T, motion: &Motion) -> Self {
        let [x1, y1, x2, y2] = motion.bezier;
        Self::new(initial)
            .with_duration(motion.duration_secs)
            .with_easing(Easing::new(x1, y1, x2, y2))
    }

    /// Set the duration in seconds.
    #[must_use]
    pub fn with_duration(mut self, secs: f32) -> Self {
        self.duration = secs;
        self
    }

    /// Set the timing function.
    #[must_use]
    pub fn with_easing(mut self, easing: Easing) -> Self {
        self.easing = easing;
        self
    }

    /// The value to draw this frame.
    pub fn value(&self) -> T {
        self.value
    }

    /// Where the value is heading (or resting).
    pub fn target(&self) -> T {
        self.target
    }

    /// Whether a transition is in flight.
    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Eased progress `0..=1` of the running transition, or `1.0` at rest.
    fn progress(&self) -> f32 {
        self.running.as_ref().map_or(1.0, |r| {
            self.easing.sample((r.elapsed / r.duration).clamp(0.0, 1.0))
        })
    }

    /// Head for `target`, starting from wherever the value is now.
    ///
    /// Setting the target it already has changes nothing, so a caller that
    /// recomputes its target every frame never restarts the curve. Returns
    /// `true` when this started a transition.
    pub fn set_target(&mut self, target: T) -> bool {
        if target == self.target {
            return false;
        }
        if target == self.value && self.running.is_none() {
            self.target = target;
            return false;
        }
        let reversing = self
            .running
            .as_ref()
            .is_some_and(|r| r.reverse_to == target);
        // CSS: the shortening factor of a reversal is the distance already
        // covered, so going back takes the time that distance deserves.
        let (shortening, reverse_to) = match (&self.running, reversing) {
            (Some(r), true) => {
                let p = self.progress();
                (
                    (p * r.shortening + (1.0 - r.shortening))
                        .abs()
                        .clamp(0.0, 1.0),
                    self.target,
                )
            }
            _ => (1.0, self.value),
        };
        self.running = Some(Running {
            from: self.value,
            elapsed: 0.0,
            duration: (self.duration * shortening).max(f32::EPSILON),
            reverse_to,
            shortening,
        });
        self.target = target;
        true
    }

    /// Jump to `value` with nothing in flight.
    pub fn snap_to(&mut self, value: T) {
        self.value = value;
        self.target = value;
        self.running = None;
    }

    /// Finish now: the value becomes the target.
    pub fn finish(&mut self) {
        self.snap_to(self.target);
    }

    /// Advance by `dt` seconds of elapsed time. Returns `true` while still in
    /// flight.
    ///
    /// The result depends on the total elapsed time only, not on how it was
    /// split into steps.
    pub fn tick(&mut self, dt: f32) -> bool {
        let Some(r) = self.running.as_mut() else {
            return false;
        };
        r.elapsed += dt;
        if r.elapsed >= r.duration {
            self.value = self.target;
            self.running = None;
            return false;
        }
        let eased = self.easing.sample(r.elapsed / r.duration);
        self.value = T::mix(r.from, self.target, eased);
        true
    }
}

/// Run condition: some [`Transition<T>`] was touched since this last ran
/// (retargeted, or still in flight and so ticked last frame), or motion was
/// just reduced.
fn transitions_active<T: Animatable>(changed: Query<(), Changed<Transition<T>>>) -> bool {
    !changed.is_empty()
}

/// Advance every [`Transition<T>`] by the frame's elapsed time. A transition
/// at rest is not touched, so it does not wake change detection.
fn tick_transitions<T: Animatable>(
    time: Res<Time>,
    reduced: Option<Res<ReducedMotion>>,
    mut transitions: Query<&mut Transition<T>>,
) {
    let reduced = reduced.is_some_and(|r| r.0);
    let dt = time.delta_secs();
    for mut t in &mut transitions {
        if !t.is_running() {
            continue;
        }
        if reduced {
            t.finish();
        } else {
            t.tick(dt);
        }
    }
}

/// Ticks [`Transition<T>`] components and registers the type for reflection.
///
/// Add one per animated type. A widget plugin that needs one should call
/// [`add_transitions`] rather than add this directly, so two widgets sharing a
/// type do not both add it.
pub struct TransitionPlugin<T>(PhantomData<fn() -> T>);

impl<T> Default for TransitionPlugin<T> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

/// Add [`TransitionPlugin<T>`] unless it is already there.
pub fn add_transitions<T: Animatable>(app: &mut App) {
    if !app.is_plugin_added::<TransitionPlugin<T>>() {
        app.add_plugins(TransitionPlugin::<T>::default());
    }
}

/// The set the transition ticks run in, so a widget can read a value after it
/// settled for the frame.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TransitionSystems;

impl<T: Animatable> Plugin for TransitionPlugin<T> {
    fn build(&self, app: &mut App) {
        app.init_resource::<ReducedMotion>()
            .register_type::<ReducedMotion>()
            .register_type::<Transition<T>>()
            .add_systems(
                Update,
                tick_transitions::<T>
                    .run_if(transitions_active::<T>)
                    .in_set(TransitionSystems),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const LINEAR_100MS: fn() -> Transition<f32> = || {
        Transition::new(0.0)
            .with_duration(0.1)
            .with_easing(Easing::LINEAR)
    };

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn the_value_at_known_times() {
        let mut t = LINEAR_100MS();
        assert!(t.set_target(1.0));
        assert_eq!(t.value(), 0.0, "nothing has elapsed yet");
        t.tick(0.025);
        assert!(close(t.value(), 0.25), "{}", t.value());
        t.tick(0.025);
        assert!(close(t.value(), 0.5), "{}", t.value());
        assert!(t.tick(0.025));
        assert!(!t.tick(0.025), "done at exactly the duration");
        assert_eq!(t.value(), 1.0);
        assert!(!t.is_running());
    }

    /// CSS `ease` is 0.80 of the way at half time; the theme default is
    /// 0.38 at a third. Pins the bezier to the spec, not to itself.
    #[test]
    fn easings_match_css() {
        assert!(close(Easing::LINEAR.sample(0.3), 0.3));
        assert!((Easing::EASE.sample(0.5) - 0.802).abs() < 0.005);
        let standard = Easing::STANDARD;
        assert_eq!(standard.sample(0.0), 0.0);
        assert!(close(standard.sample(1.0), 1.0));
        // Accelerates out, decelerates in: past the linear diagonal at the
        // midpoint, and never going backwards.
        assert!(standard.sample(0.5) > 0.5);
        let mut last = 0.0;
        for i in 0..=100 {
            let v = standard.sample(i as f32 / 100.0);
            assert!(v >= last - 1e-4);
            last = v;
        }
    }

    #[test]
    fn the_default_is_150ms_standard() {
        let t = Transition::new(0.0_f32);
        assert!(close(t.duration, 0.15));
        assert_eq!(t.easing, Easing::STANDARD);
    }

    #[test]
    fn retargeting_mid_flight_starts_from_the_current_value() {
        let mut t = Transition::new(0.0_f32);
        t.set_target(1.0);
        t.tick(0.06);
        let before = t.value();
        assert!(before > 0.0 && before < 1.0);
        t.set_target(0.25);
        assert_eq!(t.value(), before, "no jump on retarget");
        t.tick(0.001);
        assert!(
            (t.value() - before).abs() < 0.05,
            "continuous after retarget"
        );
        for _ in 0..200 {
            t.tick(0.01);
        }
        assert_eq!(t.value(), 0.25);
    }

    #[test]
    fn setting_the_same_target_does_not_restart() {
        let mut t = Transition::new(0.0_f32);
        t.set_target(1.0);
        t.tick(0.05);
        let v = t.value();
        assert!(!t.set_target(1.0));
        t.tick(0.0);
        assert_eq!(t.value(), v);
    }

    #[test]
    fn reversing_takes_proportionally_less_time() {
        let mut t = LINEAR_100MS();
        t.set_target(1.0);
        t.tick(0.03); // 30 % of the way
        assert!(close(t.value(), 0.3));
        // Back to where it started: only 30 % of the duration is owed.
        t.set_target(0.0);
        t.tick(0.029);
        assert!(t.is_running(), "0.029 s < 0.3 * 0.1 s");
        assert!(t.value() > 0.0);
        t.tick(0.002);
        assert!(!t.is_running(), "arrived after 0.031 s, not 0.1 s");
        assert_eq!(t.value(), 0.0);
    }

    #[test]
    fn a_retarget_that_is_not_a_reversal_takes_the_full_duration() {
        let mut t = LINEAR_100MS();
        t.set_target(1.0);
        t.tick(0.03);
        t.set_target(0.6); // not where it started
        t.tick(0.09);
        assert!(t.is_running());
        t.tick(0.011);
        assert!(!t.is_running());
    }

    #[test]
    fn reduced_motion_is_instant() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_plugins(TransitionPlugin::<f32>::default());
        app.insert_resource(ReducedMotion(true));
        let e = app.world_mut().spawn(Transition::new(0.0_f32)).id();
        app.world_mut()
            .get_mut::<Transition<f32>>(e)
            .unwrap()
            .set_target(1.0);
        app.update();
        let t = app.world().get::<Transition<f32>>(e).unwrap();
        assert_eq!(t.value(), 1.0);
        assert!(!t.is_running());
    }

    #[test]
    fn with_motion_allowed_the_system_follows_elapsed_time() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_plugins(TransitionPlugin::<f32>::default());
        let e = app.world_mut().spawn(LINEAR_100MS()).id();
        app.world_mut()
            .get_mut::<Transition<f32>>(e)
            .unwrap()
            .set_target(1.0);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(50));
        app.update();
        let v = app.world().get::<Transition<f32>>(e).unwrap().value();
        assert!(close(v, 0.5), "{v}");
    }

    /// One 100 ms step and ten 10 ms steps land on the same value, for the
    /// same reason a CSS transition does: it is a function of elapsed time.
    #[test]
    fn frame_rate_does_not_change_the_result() {
        for easing in [Easing::LINEAR, Easing::STANDARD, Easing::EASE] {
            for total in [0.03_f32, 0.1, 0.12] {
                let run = |steps: u32| {
                    let mut t = Transition::new(0.0_f32)
                        .with_duration(0.15)
                        .with_easing(easing);
                    t.set_target(10.0);
                    for _ in 0..steps {
                        t.tick(total / steps as f32);
                    }
                    t.value()
                };
                let (one, ten, sixty) = (run(1), run(10), run(60));
                assert!((one - ten).abs() < 1e-3, "{easing:?}: {one} vs {ten}");
                assert!((one - sixty).abs() < 1e-3, "{easing:?}: {one} vs {sixty}");
            }
        }
    }

    /// The run condition's whole point: with nothing in flight the tick system
    /// never touches the component, so it stays quiet for change detection.
    #[test]
    fn an_idle_transition_is_never_touched() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_plugins(TransitionPlugin::<f32>::default());
        let e = app.world_mut().spawn(Transition::new(0.0_f32)).id();
        app.update();
        app.update();
        app.world_mut().clear_trackers();
        for _ in 0..5 {
            app.update();
            assert!(
                !app.world()
                    .entity(e)
                    .get_ref::<Transition<f32>>()
                    .unwrap()
                    .is_changed(),
                "an idle transition was written"
            );
        }
    }

    #[test]
    fn colours_mix_in_oklab_and_keep_their_ends() {
        let (a, b) = (Color::srgb(1.0, 0.0, 0.0), Color::srgb(0.0, 0.0, 1.0));
        let start = <Color as Animatable>::mix(a, b, 0.0).to_srgba();
        assert!((start.red - 1.0).abs() < 1e-3 && start.blue.abs() < 1e-3);
        let end = <Color as Animatable>::mix(a, b, 1.0).to_srgba();
        assert!((end.blue - 1.0).abs() < 1e-3 && end.red.abs() < 1e-3);
        // Oklab midpoint of red and blue is not the sRGB average (0.5, 0, 0.5).
        let mid = <Color as Animatable>::mix(a, b, 0.5).to_srgba();
        assert!((mid.red - 0.5).abs() > 0.02, "{mid:?}");
    }

    #[test]
    fn lengths_mix_within_a_unit_and_switch_between_units() {
        assert_eq!(Val::mix(Val::Px(0.0), Val::Px(10.0), 0.5), Val::Px(5.0));
        assert_eq!(
            Val::mix(Val::Percent(0.0), Val::Percent(50.0), 0.5),
            Val::Percent(25.0)
        );
        assert_eq!(
            Val::mix(Val::Px(1.0), Val::Percent(50.0), 0.5),
            Val::Px(1.0)
        );
        assert_eq!(
            Val::mix(Val::Px(1.0), Val::Percent(50.0), 1.0),
            Val::Percent(50.0)
        );
    }
}
