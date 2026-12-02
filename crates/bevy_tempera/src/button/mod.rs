//! Button widget — bevy_ui-based.
//!
//! Built on top of [`bevy::ui_widgets::Button`] (headless behavior: press
//! tracking, click + keyboard `Activate`, hover, focus, disabled).
//! Tempera adds the visuals — rounded rect, variant colors, optional
//! border, hover/press feedback, text and/or icon content.
//!
//! ## Composition
//!
//! Buttons are described by **small, independent components**, not a
//! single fat config struct:
//!
//! - [`Button`] (re-exported from bevy_ui_widgets) — the behavior marker
//! - [`ButtonVariant`] — visual style enum (Default / Secondary / Outline / Ghost / Link / Destructive)
//! - [`ButtonSize`] — sizing enum (Xs / Sm / Md / Lg)
//! - [`InteractionDisabled`](bevy::ui::InteractionDisabled) (Bevy built-in) — disabled state
//!
//! Insert / remove these independently to change a button at runtime.
//! Missing variant / size default to `Default` / `Md`.
//!
//! ## Spawning
//!
//! ```ignore
//! use bevy_tempera::button::{spawn_button, ButtonContent, ButtonVariant};
//!
//! let id = spawn_button(
//!     &mut commands,
//!     &style,
//!     ButtonContent::text("Save"),
//!     ButtonVariant::Default,
//! );
//! commands.entity(id).observe(|_: On<Activate>| info!("clicked!"));
//! ```

use bevy::prelude::*;

mod components;
mod spawn;
mod systems;

/// The button is the currently-chosen one of a set: insert to select, remove
/// to deselect. Bevy's own marker (re-exported); tempera's button repaints one
/// step up from its variant's resting fill while it is present.
pub use bevy::ui::Selected;
pub use bevy::ui_widgets::{Activate, Button};
pub use components::{ButtonSize, ButtonVariant, IconTint, TemperaButton};
pub use spawn::{ButtonContent, ButtonStyle, spawn_button, spawn_button_sized};

/// Adds the button styling systems.
pub struct ButtonStylePlugin;

impl Plugin for ButtonStylePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<components::TemperaButton>();
        app.register_type::<components::IconTint>();
        app.register_type::<components::ButtonVariant>();
        app.register_type::<components::ButtonSize>();
        app.add_systems(
            Update,
            (
                systems::repaint_buttons.in_set(crate::TemperaSystems::Repaint),
                systems::repaint_button_labels.in_set(crate::TemperaSystems::Repaint),
                systems::repaint_icon_tints.in_set(crate::TemperaSystems::Repaint),
            ),
        );
    }
}
