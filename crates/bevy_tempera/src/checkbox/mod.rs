//! Checkbox — small square with an animated check glyph.
//!
//! Built on top of [`bevy::ui_widgets::Checkbox`]. Headless behavior
//! (click / Space / Enter toggle, focus tracking, accessibility role)
//! is owned by Bevy; tempera adds the visuals.
//!
//! A click proposes a change: the checkbox emits `ValueChange<bool>` and
//! leaves [`Checked`] alone. The app decides — either by applying the value
//! itself, or by opting in to [`bevy::ui_widgets::checkbox_self_update`]
//! (or [`crate::TemperaSelfUpdatePlugin`], which adds it with the other
//! self-update observers).
//!
//! ## Composition
//!
//! - [`Checkbox`] — behavior marker
//! - [`Checked`] (Bevy built-in) — checked state
//! - [`CheckGlyph`] — child marker; visibility toggled with `Checked`
//! - [`InteractionDisabled`] — disabled state
//!
//! Observe `ValueChange<bool>` on the root entity to react to flips, and
//! insert or remove [`Checked`] in response.

use bevy::ecs::schedule::common_conditions::any_match_filter;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;

use crate::anim::Transition;

mod components;
mod spawn;
mod systems;

pub use bevy::ui::Checked;
pub use bevy::ui_widgets::{Checkbox, ValueChange};
pub use components::{CheckGlyph, TemperaCheckbox};
pub use spawn::{CheckboxStyle, spawn_checkbox};

/// Adds the checkbox styling systems.
pub struct CheckboxStylePlugin;

impl Plugin for CheckboxStylePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<components::TemperaCheckbox>();
        app.register_type::<components::CheckGlyph>();
        crate::anim::add_transitions::<f32>(app);
        app.add_systems(
            Update,
            (
                systems::retarget_checkbox.run_if(
                    any_match_filter::<(With<TemperaCheckbox>, Changed<Checked>)>
                        .or_else(crate::checked_removed_on::<TemperaCheckbox>),
                ),
                systems::repaint_checkbox.run_if(
                    crate::repaint_needed_on::<
                        TemperaCheckbox,
                        Or<(Changed<Checked>, Changed<InteractionDisabled>)>,
                    >
                        .or_else(crate::checked_removed_on::<TemperaCheckbox>),
                ),
                systems::drive_checkbox
                    .run_if(any_match_filter::<(With<TemperaCheckbox>, Changed<Transition<f32>>)>)
                    .after(crate::anim::TransitionSystems),
            )
                .chain()
                .in_set(crate::TemperaSystems::Repaint),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::SystemState;

    /// Unchecking from code removes `Checked`, which `Changed<Checked>` cannot
    /// see; the repaint must still run.
    #[test]
    fn unchecking_from_code_repaints() {
        let mut app = crate::test_support::host_app();
        app.add_plugins(crate::theme::TemperaThemePlugin)
            .add_plugins(CheckboxStylePlugin);

        let mut state: SystemState<(Commands, CheckboxStyle)> = SystemState::new(app.world_mut());
        let e = {
            let (mut commands, style) = state.get(app.world()).expect("theme present");
            spawn_checkbox(&mut commands, &style, true)
        };
        state.apply(app.world_mut());
        app.update();
        app.update();

        let palette = app.world().resource::<crate::theme::ColorPalette>().clone();
        assert_eq!(
            app.world().get::<BackgroundColor>(e).unwrap().0,
            palette.primary
        );

        app.world_mut().entity_mut(e).remove::<Checked>();
        app.update();

        assert_eq!(
            app.world().get::<BackgroundColor>(e).unwrap().0,
            palette.background,
            "removing Checked must repaint the checkbox"
        );
    }
}
