//! Toast — non-modal notifications, entity-native.
//!
//! Each toast is an entity. Spawn with [`spawn`], [`spawn_error`], or the
//! [`ToastSpec`] builder. The behaviour — clock, expiry, queue order, close
//! button, accessibility — is `bevy_tempera_widgets::toast`; this module is the
//! appearance and the layout: the card, the accent dot, the progress bar, the
//! stack's corner and the slide-in.
//!
//! ```ignore
//! use bevy_tempera::toast;
//!
//! fn save(mut commands: Commands) {
//!     toast::spawn(&mut commands, "Project saved");
//!     toast::spawn_error(&mut commands, "Save failed");
//! }
//! ```
//!
//! # A toast does not remove itself
//!
//! When a toast's time is up it fires [`ToastExpired`] and **stays**; a close
//! click (or the stack's cap) fires [`ToastDismissed`] and it stays too. The
//! app decides: handle the events, or add [`TemperaSelfUpdatePlugin`](
//! crate::TemperaSelfUpdatePlugin) (or just [`toast_self_update`] and
//! [`toast_dismiss_self_update`]) to have them despawn the toast.
//!
//! # Layout
//!
//! Toasts are children of one absolutely positioned [`ToastStackRoot`], placed
//! at the corner [`ToastConfig::position`] names. Each toast is offset from the
//! root by the measured `ComputedNode` height of the toasts newer than it (the
//! newest sits at the corner). Nothing reads the window.
//!
//! # Long-running work
//!
//! Report progress against an id you already have and the toast is created on
//! the first call and updated in place after:
//!
//! ```ignore
//! toast::progress(&mut commands, "export", "Rendering audio…", Some(0.4));
//! toast::progress(&mut commands, "export", "Writing file…", Some(0.9));
//! toast::complete(&mut commands, "export", "Exported", true);
//! ```
//!
//! `None` for the fraction means indeterminate. A toast tracking work never
//! expires; [`complete`] restarts its countdown from that moment.

use bevy::prelude::*;
use bevy::reflect::Reflect;

mod components;
mod systems;

pub use bevy_tempera_widgets::toast::{
    ProgressToast, Toast, ToastBehaviorPlugin, ToastClose, ToastCreated, ToastDismissReason,
    ToastDismissed, ToastDismissible, ToastDuration, ToastEnded, ToastExpired, ToastMessage,
    ToastShowProgress, ToastSpec, ToastStack, ToastState, ToastSystems, ToastTitle, ToastVariant,
    complete, progress, spawn, spawn_error, toast_dismiss_self_update, toast_self_update,
};
pub use components::{
    ToastMessageText, ToastPosition, ToastProgressFill, ToastStackRoot, ToastStyled, ToastTitleText,
};

/// Toast-stack appearance configuration. Mutate to change where toasts anchor
/// or how wide they render. (The cap is `ToastStack::max`.)
#[derive(Resource, Reflect, Clone, Debug)]
#[reflect(Resource, Default)]
pub struct ToastConfig {
    /// Which corner or edge the stack anchors to.
    pub position: ToastPosition,
    /// Toast width in logical pixels.
    pub width: f32,
}

impl Default for ToastConfig {
    fn default() -> Self {
        Self {
            position: ToastPosition::default(),
            width: 356.0,
        }
    }
}

/// Adds the toast styling systems.
pub struct ToastStylePlugin;

impl Plugin for ToastStylePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<bevy_tempera_widgets::TemperaWidgetsPlugin>() {
            app.add_plugins(bevy_tempera_widgets::TemperaWidgetsPlugin);
        }
        crate::anim::add_transitions::<f32>(app);
        app.init_resource::<ToastConfig>()
            .register_type::<ToastConfig>()
            .register_type::<ToastPosition>()
            .register_type::<ToastStyled>()
            .register_type::<ToastStackRoot>()
            .register_type::<ToastMessageText>()
            .register_type::<ToastTitleText>()
            .register_type::<ToastProgressFill>()
            .add_systems(
                Update,
                (
                    systems::reconcile_toast_ui,
                    systems::tick_toasts.run_if(any_with_component::<ToastStyled>),
                )
                    .chain()
                    .after(ToastSystems::Order)
                    .after(crate::anim::TransitionSystems)
                    .in_set(crate::TemperaSystems::Sync),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::TemperaThemePlugin;

    fn app(self_update: bool) -> App {
        let mut app = crate::test_support::host_app();
        app.add_plugins((TemperaThemePlugin, ToastStylePlugin));
        if self_update {
            app.add_plugins(crate::TemperaSelfUpdatePlugin);
        }
        app.update();
        app
    }

    #[test]
    fn a_toast_is_its_own_card_under_the_stack_root() {
        let mut app = app(false);
        let toast = {
            let mut commands = app.world_mut().commands();
            ToastSpec::new("Saved")
                .title("Project")
                .spawn(&mut commands)
        };
        app.update();

        let root = app
            .world_mut()
            .query_filtered::<Entity, With<ToastStackRoot>>()
            .single(app.world())
            .expect("one stack root");
        assert!(app.world().get::<ToastStyled>(toast).is_some());
        assert_eq!(app.world().get::<ChildOf>(toast).map(|c| c.0), Some(root));
        assert!(
            app.world().get::<Node>(toast).is_some(),
            "the toast is the node"
        );
        let closes = app
            .world_mut()
            .query_filtered::<Entity, With<ToastClose>>()
            .iter(app.world())
            .count();
        assert_eq!(closes, 1, "a dismissible toast has a close button");
    }

    #[test]
    fn one_despawn_takes_the_whole_toast_with_it() {
        let mut app = app(true);
        let toast = {
            let mut commands = app.world_mut().commands();
            ToastSpec::new("Saved").spawn(&mut commands)
        };
        app.update();
        app.world_mut().trigger(ToastDismissed {
            entity: toast,
            reason: ToastDismissReason::Closed,
        });
        app.update();
        assert!(app.world().get_entity(toast).is_err());
        let texts = app
            .world_mut()
            .query_filtered::<Entity, With<ToastMessageText>>()
            .iter(app.world())
            .count();
        assert_eq!(texts, 0, "no orphaned subtree");
    }

    #[test]
    fn without_self_update_a_dismissed_toast_stays() {
        let mut app = app(false);
        let toast = {
            let mut commands = app.world_mut().commands();
            ToastSpec::new("Saved").spawn(&mut commands)
        };
        app.update();
        app.world_mut().trigger(ToastDismissed {
            entity: toast,
            reason: ToastDismissReason::Closed,
        });
        app.update();
        assert!(app.world().get_entity(toast).is_ok());
    }

    #[test]
    fn a_progress_toast_shows_a_bar() {
        let mut app = app(false);
        app.world_mut().commands().queue(|world: &mut World| {
            progress(&mut world.commands(), "export", "Exporting", Some(0.5));
        });
        app.update();
        app.update();
        let width = app
            .world_mut()
            .query_filtered::<&Node, With<ToastProgressFill>>()
            .single(app.world())
            .expect("a bar")
            .width;
        assert_eq!(width, Val::Percent(50.0));
    }
}
