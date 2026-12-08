//! Slider widget — bevy_ui-based.
//!
//! Built on top of [`bevy::ui_widgets::Slider`] (headless behavior:
//! drag, arrow-key step, snap / drag / step track-click modes, value
//! events). Tempera adds:
//!
//! 1. **Visual structure** — track + filled portion + thumb child marked
//!    with [`SliderThumb`].
//! 2. **Style-sync** — moves the thumb's `left` and resizes the fill
//!    based on the current [`SliderValue`].
//!
//! The slider only proposes: drag and keyboard input emit
//! [`ValueChange<f32>`] and [`SliderValue`] does not move until the app
//! writes it — or opts in to [`slider_self_update`] (also added by
//! [`crate::TemperaSelfUpdatePlugin`]).
//!
//! ## Composition
//!
//! - [`Slider`] (re-exported from bevy_ui_widgets) — behavior + drag
//! - [`SliderValue`] / [`SliderRange`] / [`SliderStep`] — value state
//! - [`SliderSize`] — visual sizing preset (Sm / Md / Lg)
//! - [`InteractionDisabled`](bevy::ui::InteractionDisabled) (Bevy built-in) — disabled state
//!
//! ## Spawning
//!
//! ```ignore
//! use bevy_tempera::slider::{spawn_slider, SliderSize};
//!
//! let id = spawn_slider(
//!     &mut commands,
//!     &style,
//!     SliderRange::new(0.0, 100.0),
//!     SliderValue(50.0),
//! );
//! commands.entity(id).observe(|on: On<ValueChange<f32>>| {
//!     info!("new value: {}", on.value);
//! });
//! ```

use bevy::prelude::*;

mod components;
mod spawn;
mod systems;

pub use bevy::ui_widgets::{
    Slider, SliderRange, SliderStep, SliderThumb, SliderValue, TrackClick, ValueChange,
};
pub use components::{SliderFill, SliderSize, SliderTrack};
pub use spawn::{SliderStyle, spawn_slider};
pub use systems::slider_self_update;

/// Adds the slider styling systems.
pub struct SliderStylePlugin;

impl Plugin for SliderStylePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<components::SliderTrack>();
        app.register_type::<components::SliderFill>();
        app.register_type::<components::SliderSize>();
        app.add_systems(
            Update,
            (
                systems::reposition_thumb.in_set(crate::TemperaSystems::Sync),
                systems::repaint_slider
                    .run_if(
                        crate::repaint_needed_on::<Slider, Changed<bevy::ui::InteractionDisabled>>,
                    )
                    .in_set(crate::TemperaSystems::Repaint),
            ),
        );
    }
}
