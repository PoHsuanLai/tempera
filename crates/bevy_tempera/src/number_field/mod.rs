//! NumberField — numeric input with +/- steppers.
//!
//! Composes a [`crate::text_input::TextInput`] flanked by two stepper buttons.
//! The behaviour — value, range, step, precision, the steppers, the buffer and
//! its commit and rollback, the spin-button accessibility — is
//! `bevy_tempera_widgets::number_field`; this module is the styled spawn.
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
//! - [`NumberField`] — root marker (requires the value, range and step)
//! - [`NumberFieldValue`] — current f32 value
//! - [`NumberFieldRange`] — min/max clamps
//! - [`NumberFieldStep`] — increment used by the steppers
//! - [`NumberFieldKind::Increment`] / `Decrement` — child marker on
//!   the two stepper buttons
//! - [`NumberFieldInput`] — the text entity

use bevy::prelude::*;

use crate::button::ButtonStylePlugin;
use crate::text_input::TextInputStylePlugin;

mod components;
mod spawn;

pub use bevy::ui_widgets::ValueChange;
pub use bevy_tempera_widgets::number_field::{
    NumberField, NumberFieldBehaviorPlugin, NumberFieldInput, NumberFieldKind,
    NumberFieldPrecision, NumberFieldRange, NumberFieldStep, NumberFieldValue, format_value,
    is_partial_number, number_char, number_field_self_update,
};
pub use components::NumberFieldConfig;
pub use spawn::{NumberFieldStyle, spawn_number_field, spawn_number_field_with};

/// Adds the number field styling systems.
pub struct NumberFieldStylePlugin;

impl Plugin for NumberFieldStylePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<bevy_tempera_widgets::TemperaWidgetsPlugin>() {
            app.add_plugins(bevy_tempera_widgets::TemperaWidgetsPlugin);
        }
        if !app.is_plugin_added::<ButtonStylePlugin>() {
            app.add_plugins(ButtonStylePlugin);
        }
        if !app.is_plugin_added::<TextInputStylePlugin>() {
            app.add_plugins(TextInputStylePlugin);
        }
    }
}
