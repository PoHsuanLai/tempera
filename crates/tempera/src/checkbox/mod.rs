//! Checkbox — small square with an animated check glyph.
//!
//! Built on top of [`bevy::ui_widgets::Checkbox`]. Headless behavior
//! (click / Space / Enter toggle, focus tracking, accessibility role)
//! is owned by Bevy; tempera adds the visuals and installs
//! [`bevy::ui_widgets::checkbox_self_update`] so the entity's
//! [`Checked`] marker tracks user input automatically.
//!
//! ## Composition
//!
//! - [`Checkbox`] — behavior marker
//! - [`Checked`] (Bevy built-in) — checked state
//! - [`CheckGlyph`] — child marker; visibility toggled with `Checked`
//! - [`InteractionDisabled`] — disabled state
//!
//! Observe `ValueChange<bool>` on the root entity to react to flips.

use bevy::prelude::*;
use bevy::ui::InteractionDisabled;

use crate::checkbox_behavior::CheckboxBehaviorPlugin;
use crate::theme::ThemePlugin;

mod components;
mod spawn;
mod systems;

pub use bevy::ui::Checked;
pub use bevy::ui_widgets::{Checkbox, ValueChange};
pub use components::{CheckGlyph, TemperaCheckbox};
pub use spawn::{CheckboxStyle, spawn_checkbox};

pub struct CheckboxStylePlugin;

impl Plugin for CheckboxStylePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<ThemePlugin>() {
            app.add_plugins(ThemePlugin);
        }
        if !app.is_plugin_added::<CheckboxBehaviorPlugin>() {
            app.add_plugins(CheckboxBehaviorPlugin);
        }
        app.add_systems(
            Update,
            (
                systems::retarget_checkbox,
                systems::repaint_checkbox.run_if(
                    crate::repaint_needed_on::<
                        TemperaCheckbox,
                        Or<(Changed<Checked>, Changed<InteractionDisabled>)>,
                    >
                        .or_else(crate::checked_removed_on::<TemperaCheckbox>),
                ),
                systems::drive_checkbox,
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
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::asset::AssetPlugin::default())
            .add_plugins(bevy::image::ImagePlugin::default())
            .add_plugins(bevy::input::InputPlugin)
            .add_plugins(bevy::input_focus::InputFocusPlugin)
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
