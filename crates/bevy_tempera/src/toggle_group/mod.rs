//! ToggleGroup — segmented control.
//!
//! Two variants, sharing visuals:
//!
//! - **Single** wraps [`bevy::ui_widgets::RadioGroup`] +
//!   [`bevy::ui_widgets::RadioButton`]. Exclusive selection. Group
//!   emits `ValueChange<Entity>` carrying the newly-selected button.
//! - **Multiple** is a row of independent [`bevy::ui_widgets::Checkbox`]es
//!   styled as toggles. Each item emits `ValueChange<bool>`.
//!
//! The group only proposes: a pick emits `ValueChange<Entity>` and `Checked`
//! does not move until the app applies it (or opts in to
//! [`bevy::ui_widgets::radio_self_update`] for single mode and
//! [`bevy::ui_widgets::checkbox_self_update`] for multiple mode, both added by
//! [`crate::TemperaSelfUpdatePlugin`]).
//!
//! ## Composition
//!
//! - [`ToggleGroup`] — root marker (carries [`ToggleGroupKind`])
//! - [`ToggleItem`] — child marker, styles a row item visually
//! - [`Checked`] — selected state (set by the app, or by an opt-in
//!   self-update observer)

use bevy::prelude::*;

mod components;
mod spawn;
mod systems;

pub use bevy::ui::Checked;
pub use bevy::ui_widgets::{RadioButton, RadioGroup, ValueChange};
pub use components::{ToggleGroup, ToggleGroupKind, ToggleItem};
pub use spawn::{ToggleGroupItem, ToggleGroupStyle, spawn_toggle_group};

/// Adds the toggle group styling systems.
pub struct ToggleGroupStylePlugin;

impl Plugin for ToggleGroupStylePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<components::ToggleGroup>();
        app.register_type::<components::ToggleGroupKind>();
        app.register_type::<components::ToggleItem>();
        // Bevy's `RadioGroupPlugin` and `CheckboxPlugin` (host-added) handle
        // the behaviour; applying a change is the app's, or the opt-in
        // `radio_self_update` / `checkbox_self_update` observers.
        app.add_systems(
            Update,
            systems::repaint_toggle_items.in_set(crate::TemperaSystems::Repaint),
        );
    }
}
