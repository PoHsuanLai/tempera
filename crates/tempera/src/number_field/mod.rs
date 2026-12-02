//! NumberField — numeric input with +/- steppers.
//!
//! Composes a [`crate::text_input::TextInput`] flanked by two
//! [`crate::button::Button`] children. The text input filters
//! non-numeric characters, and the steppers nudge the value by
//! [`NumberFieldStep`].
//!
//! ## Widgets propose, the app decides
//!
//! The field never writes [`NumberFieldValue`] on user input. A stepper click
//! emits `ValueChange<f32>` with `is_final = true`; typing emits one with
//! `is_final = false` for each edit that parses to a new value, then a final
//! one when the edit is committed with Enter or when the text loses focus.
//! Every proposed value is already clamped to [`NumberFieldRange`].
//!
//! The text buffer shows what was typed, but the committed value changes only
//! when the app writes it — or opts in to [`number_field_self_update`] (also
//! added by [`crate::TemperaSelfUpdatePlugin`]). On commit, and whenever the
//! buffer holds something no number can grow into, the buffer is rolled back
//! to the committed value's text.
//!
//! Known gap: blur is detected from `InputFocus` changes, so a field removed
//! from the world while focused never commits.
//!
//! ## Composition
//!
//! - [`NumberField`] — root marker
//! - [`NumberFieldValue`] — current f32 value
//! - [`NumberFieldRange`] — min/max clamps
//! - [`NumberFieldStep`] — increment used by the steppers
//! - [`NumberFieldKind::Increment`] / `Decrement` — child marker on
//!   the two stepper buttons

use bevy::prelude::*;

use crate::button::ButtonStylePlugin;
use crate::text_input::TextInputStylePlugin;

mod components;
mod spawn;
mod systems;

pub use bevy::ui_widgets::ValueChange;
pub use components::{
    NumberField, NumberFieldConfig, NumberFieldKind, NumberFieldPrecision, NumberFieldRange,
    NumberFieldStep, NumberFieldValue,
};
pub use spawn::{NumberFieldStyle, spawn_number_field, spawn_number_field_configured};
pub use systems::number_field_self_update;

pub struct NumberFieldPlugin;

impl Plugin for NumberFieldPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<ButtonStylePlugin>() {
            app.add_plugins(ButtonStylePlugin);
        }
        if !app.is_plugin_added::<TextInputStylePlugin>() {
            app.add_plugins(TextInputStylePlugin);
        }
        app.add_observer(systems::stepper_on_activate)
            .add_observer(systems::commit_on_submit);
        app.add_systems(
            Update,
            (
                systems::sync_buffer_from_value,
                systems::reject_invalid_buffer,
                systems::propose_from_buffer,
                systems::commit_on_blur,
            )
                .chain()
                .in_set(crate::TemperaSystems::Sync),
        );
    }
}
