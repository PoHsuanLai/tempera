//! The command dispatch and keybind plugin.

use bevy::prelude::*;

use crate::binding::{apply_saved_bindings, strip_unbound_keybinds};
use crate::command::CommandRegistry;
use crate::dispatch::{
    DispatchWhileTyping, FiresWhileTyping, HeldClaims, dispatch_commands, dispatch_has_work,
    drain_held_claims, window_lost_focus,
};
use crate::persist::SavedKeybinds;

/// Keybinds and commands.
///
/// ```
/// use bevy::prelude::*;
/// use tempera_input::TemperaInputPlugin;
///
/// let mut app = App::new();
/// app.add_plugins(TemperaInputPlugin);
/// ```
///
/// Initializes [`SavedKeybinds`] with defaults only if absent, so a host app
/// that already loaded overrides from disk and inserted [`SavedKeybinds`]
/// keeps its loaded bindings.
///
/// # Persisting keybinds
///
/// The plugin does no file I/O. [`SavedKeybinds`] is a serde `Resource`;
/// `rebind` / `reset_binding` mutate it through `ResMut`, so Bevy change
/// detection is the "save now" signal (it also fires once on the first frame
/// after insertion, which is harmless):
///
/// ```no_run
/// use bevy::prelude::*;
/// use tempera_input::{SavedKeybinds, TemperaInputPlugin};
///
/// fn load() -> SavedKeybinds {
///     std::fs::read("keybinds.json")
///         .ok()
///         .and_then(|b| serde_json::from_slice(&b).ok())
///         .unwrap_or_default()
/// }
///
/// fn save(saved: Res<SavedKeybinds>) {
///     if let Ok(bytes) = serde_json::to_vec_pretty(&*saved) {
///         let _ = std::fs::write("keybinds.json", bytes);
///     }
/// }
///
/// App::new()
///     .insert_resource(load())
///     .add_plugins(TemperaInputPlugin)
///     .add_systems(Update, save.run_if(resource_changed::<SavedKeybinds>));
/// ```
#[derive(Default)]
pub struct TemperaInputPlugin;

impl Plugin for TemperaInputPlugin {
    fn build(&self, app: &mut App) {
        #[cfg(feature = "widgets")]
        if !app.is_plugin_added::<crate::widgets::TemperaInputWidgetsPlugin>() {
            app.add_plugins(crate::widgets::TemperaInputWidgetsPlugin);
        }
        app.register_type::<crate::chord::Chord>()
            .register_type::<crate::command::CommandId>()
            .register_type::<crate::command::CommandLabel>()
            .register_type::<crate::command::CommandMarker>()
            .register_type::<crate::command::Keybind>()
            .register_type::<crate::command::BindScope>()
            .register_type::<crate::command::OnPress>()
            .register_type::<crate::command::OnRelease>()
            .register_type::<CommandRegistry>()
            .register_type::<crate::condition::When>()
            .register_type::<crate::condition::Priority>()
            .register_type::<HeldClaims>()
            .register_type::<DispatchWhileTyping>()
            .register_type::<FiresWhileTyping>()
            .register_type::<SavedKeybinds>()
            .register_type::<crate::capture::ChordCapture>()
            .init_resource::<SavedKeybinds>()
            .init_resource::<CommandRegistry>()
            .init_resource::<HeldClaims>()
            .init_resource::<DispatchWhileTyping>()
            // Registry upkeep lives in `CommandId`'s add/remove hooks, so a
            // despawned command's id is freed at the despawn, not a frame
            // later — otherwise a remove-then-re-add in one frame trips the
            // duplicate-id guard.
            // Overrides land in `PostStartup`, after every plugin has had its
            // `Startup` chance to register commands — an override applied
            // before its command exists would be silently lost.
            .add_systems(
                PostStartup,
                (apply_saved_bindings, strip_unbound_keybinds).chain(),
            )
            .add_message::<crate::capture::ChordCaptured>()
            // Before dispatch, and dispatch is suppressed while it runs.
            // Recording `Cmd+S` must not *also* save: the recorder and the
            // dispatcher read the same `ButtonInput`, so without this a user
            // rebinding a shortcut fires whatever that shortcut currently
            // does, every time they try to change it.
            .add_systems(
                Update,
                crate::capture::capture_chord
                    .run_if(resource_exists::<crate::capture::ChordCapture>)
                    .before(CommandDispatch),
            )
            .add_systems(
                Update,
                dispatch_commands
                    .in_set(CommandDispatch)
                    .run_if(dispatch_has_work)
                    .run_if(not(resource_exists::<crate::capture::ChordCapture>)),
            )
            // Losing the window is the one way a held command can miss its
            // release: the key comes up while another app has focus, so we
            // never see it. Drain instead of stranding the claim.
            .add_systems(
                Update,
                drain_held_claims
                    .run_if(window_lost_focus)
                    .after(CommandDispatch),
            );
    }
}

/// The set [`dispatch_commands`] runs in, so an app can order its own systems
/// around command handling.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CommandDispatch;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::command::{AppCommandExt, CommandLabel, CommandRegistry, cmd, on_press};

    struct Undo;
    impl Command for Undo {
        const ID: &'static str = "edit.undo";
    }

    #[test]
    fn rebinding_marks_saved_keybinds_changed() {
        use crate::chord::key;
        let mut app = App::new();
        app.add_plugins(TemperaInputPlugin);
        app.spawn_command(cmd::<Undo>((CommandLabel::new("Undo"), on_press(|_| {}))));
        app.update();
        app.update();
        // Clear the first-frame change flag, then observe a rebind.
        app.world_mut().clear_trackers();
        crate::binding::rebind(app.world_mut(), "edit.undo", Some(key(KeyCode::KeyU))).unwrap();
        assert!(
            app.world().resource_ref::<SavedKeybinds>().is_changed(),
            "hosts persist on Changed<SavedKeybinds>"
        );
    }

    #[test]
    fn registry_upkeep_is_wired_by_the_plugin() {
        let mut app = App::new();
        app.add_plugins(TemperaInputPlugin);
        app.spawn_command(cmd::<Undo>((CommandLabel::new("Undo"), on_press(|_| {}))));

        let entity = app
            .world()
            .resource::<CommandRegistry>()
            .get("edit.undo")
            .expect("registered");

        app.world_mut().entity_mut(entity).despawn();

        assert!(
            app.world()
                .resource::<CommandRegistry>()
                .get("edit.undo")
                .is_none(),
            "the plugin must wire the CommandId hooks"
        );
    }

    #[test]
    fn a_command_can_be_replaced_within_one_frame() {
        // Re-registering after a despawn is what a reloading extension does.
        // If id release were deferred, the re-add would hit the duplicate
        // guard and the command would vanish.
        let mut app = App::new();
        app.add_plugins(TemperaInputPlugin);
        app.spawn_command(cmd::<Undo>((CommandLabel::new("v1"), on_press(|_| {}))));

        let first = app
            .world()
            .resource::<CommandRegistry>()
            .get("edit.undo")
            .unwrap();
        app.world_mut().entity_mut(first).despawn();

        app.spawn_command(cmd::<Undo>((CommandLabel::new("v2"), on_press(|_| {}))));

        let second = app.world().resource::<CommandRegistry>().get("edit.undo");
        assert!(second.is_some(), "re-registration must succeed");
        assert_ne!(second, Some(first));
    }

    #[test]
    fn input_types_are_registered_for_reflection() {
        use bevy::ecs::reflect::{ReflectComponent, ReflectResource};
        use std::any::TypeId;

        let mut app = App::new();
        app.add_plugins(TemperaInputPlugin);
        let registry = app.world().resource::<AppTypeRegistry>().read();
        assert!(
            registry
                .get_type_data::<ReflectComponent>(TypeId::of::<crate::command::CommandId>())
                .is_some()
        );
        assert!(
            registry
                .get_type_data::<ReflectResource>(TypeId::of::<SavedKeybinds>())
                .is_some()
        );
    }
}
