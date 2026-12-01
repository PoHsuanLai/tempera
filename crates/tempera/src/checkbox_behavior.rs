//! Shared behavior layer for [`crate::checkbox`] and [`crate::switch`].
//!
//! Both widgets sit on top of [`bevy::ui_widgets::Checkbox`]. This
//! plugin installs Bevy's `CheckboxPlugin` (event observers) plus
//! [`bevy::ui_widgets::checkbox_self_update`] (auto-toggles the
//! `Checked` marker on `ValueChange<bool>`). Splitting this out keeps
//! the per-widget plugins free of duplicate registrations.

use bevy::prelude::*;
use bevy::ui_widgets::checkbox_self_update;

pub struct CheckboxBehaviorPlugin;

impl Plugin for CheckboxBehaviorPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(checkbox_self_update);
    }
}
