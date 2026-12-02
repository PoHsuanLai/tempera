//! Live command-keybind resolution for `crate::tooltip::Tooltip`.

#[cfg(test)]
use crate::tooltip::TooltipShortcutExt as _;
use crate::tooltip::{Tooltip, TooltipHover};
use bevy::prelude::*;

use bevy_tempera_input::{CommandId, CommandRegistry, Keybind};

/// This tooltip's chord is whatever `0` is bound to, read fresh on each hover.
#[derive(Component, Clone, Debug, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct TooltipShortcutFor(pub CommandId);

/// Write each hovered tooltip's chord from the command it tracks.
pub fn resolve_command_shortcuts(
    registry: Option<Res<CommandRegistry>>,
    keybinds: Query<&Keybind>,
    mut hovered: Query<(&TooltipShortcutFor, &mut Tooltip), Added<TooltipHover>>,
) {
    let Some(registry) = registry else { return };

    for (tracks, mut tooltip) in &mut hovered {
        let resolved = registry
            .get(tracks.0.as_str())
            .and_then(|command| keybinds.get(command).ok())
            .map(|bind| crate::kbd::KbdChord::from(bind.0.clone()).0);

        if tooltip.shortcut != resolved {
            tooltip.shortcut = resolved;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_tempera_input::TemperaInputPlugin;
    use bevy_tempera_input::chord::key;
    use bevy_tempera_input::{AppCommandExt, CommandLabel, dyn_cmd, on_press};

    fn app_with(chord: Option<bevy_tempera_input::Chord>) -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins(TemperaInputPlugin)
            .add_systems(Update, resolve_command_shortcuts);

        app.spawn_command(dyn_cmd(
            "view.toggle",
            (CommandLabel::new("Toggle"), on_press(|_| {})),
        ));
        let command = app
            .world()
            .resource::<CommandRegistry>()
            .get("view.toggle")
            .expect("just registered");
        if let Some(chord) = chord {
            app.world_mut().entity_mut(command).insert(Keybind(chord));
        }

        let button = app
            .world_mut()
            .spawn((
                Tooltip::new("Toggle"),
                TooltipShortcutFor(CommandId("view.toggle".to_owned())),
            ))
            .id();

        app.update();
        (app, command, button)
    }

    fn hover(app: &mut App, button: Entity) {
        app.world_mut()
            .entity_mut(button)
            .insert(TooltipHover { started_at: 0.0 });
        app.update();
    }

    fn unhover(app: &mut App, button: Entity) {
        app.world_mut().entity_mut(button).remove::<TooltipHover>();
        app.update();
    }

    fn chips(app: &App, button: Entity) -> Option<Vec<String>> {
        app.world()
            .get::<Tooltip>(button)
            .expect("button exists")
            .shortcut
            .as_ref()
            .cloned()
    }

    #[test]
    fn hovering_shows_what_the_command_is_bound_to() {
        let (mut app, _, button) = app_with(Some(key(KeyCode::KeyB)));
        hover(&mut app, button);

        assert_eq!(chips(&app, button), Some(vec!["B".to_owned()]));
    }

    #[test]
    fn nothing_is_resolved_before_the_pointer_arrives() {
        let (app, _, button) = app_with(Some(key(KeyCode::KeyB)));

        assert_eq!(
            chips(&app, button),
            None,
            "resolving early would be a cache, which is what this avoids"
        );
    }

    #[test]
    fn a_rebind_between_hovers_shows_the_new_chord() {
        let (mut app, command, button) = app_with(Some(key(KeyCode::KeyB)));
        hover(&mut app, button);
        assert_eq!(chips(&app, button), Some(vec!["B".to_owned()]));

        unhover(&mut app, button);
        app.world_mut()
            .entity_mut(command)
            .insert(Keybind(key(KeyCode::KeyZ)));
        hover(&mut app, button);

        assert_eq!(chips(&app, button), Some(vec!["Z".to_owned()]));
    }

    #[test]
    fn an_unbind_between_hovers_clears_the_chord() {
        let (mut app, command, button) = app_with(Some(key(KeyCode::KeyB)));
        hover(&mut app, button);
        assert!(chips(&app, button).is_some(), "bound on the first hover");

        unhover(&mut app, button);
        app.world_mut().entity_mut(command).remove::<Keybind>();
        hover(&mut app, button);

        assert_eq!(
            chips(&app, button),
            None,
            "a cleared binding must clear the chord"
        );
    }

    #[test]
    fn a_command_with_no_binding_shows_no_chord() {
        let (mut app, _, button) = app_with(None);
        hover(&mut app, button);

        assert_eq!(chips(&app, button), None);
    }

    #[test]
    fn an_id_nothing_claims_shows_no_chord() {
        let mut app = App::new();
        app.add_plugins(TemperaInputPlugin)
            .add_systems(Update, resolve_command_shortcuts);
        let button = app
            .world_mut()
            .spawn((
                Tooltip::new("Nothing"),
                TooltipShortcutFor(CommandId("no.such.command".to_owned())),
            ))
            .id();
        app.update();
        hover(&mut app, button);

        assert_eq!(chips(&app, button), None);
    }

    #[test]
    fn a_literal_chord_is_left_alone() {
        let (mut app, command, _) = app_with(Some(key(KeyCode::KeyB)));
        let literal = app
            .world_mut()
            .spawn(Tooltip::new("Dismiss").shortcut(KeyCode::Escape))
            .id();

        app.world_mut().entity_mut(command).remove::<Keybind>();
        hover(&mut app, literal);

        assert_eq!(
            chips(&app, literal),
            Some(vec!["⎋".to_owned()]),
            "an untracked tooltip keeps what its caller wrote"
        );
    }

    #[test]
    fn a_tooltip_spawned_after_its_command_still_resolves() {
        let (mut app, _, _) = app_with(Some(key(KeyCode::KeyB)));

        let late = app
            .world_mut()
            .spawn((
                Tooltip::new("Late"),
                TooltipShortcutFor(CommandId("view.toggle".to_owned())),
            ))
            .id();
        app.update();
        hover(&mut app, late);

        assert_eq!(chips(&app, late), Some(vec!["B".to_owned()]));
    }
}
