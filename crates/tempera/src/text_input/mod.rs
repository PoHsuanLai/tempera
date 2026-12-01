//! TextInput — single-line editable text field.
//!
//! Wraps Bevy's built-in [`bevy::ui_widgets::TextInput`] and
//! [`bevy::text::EditableText`]. Bevy owns editing behavior (caret
//! movement, selection, clipboard, IME shaping, character filters);
//! tempera adds the styled surround, hover/focus tint, placeholder
//! display, and [`SubmitText`] on Enter.
//!
//! ## Composition
//!
//! - [`TextInput`] — tempera marker on the styled surround
//! - [`BevyTextInput`] ([`bevy::ui_widgets::TextInput`]) +
//!   [`EditableText`] — behavior + text buffer on the inner entity
//! - [`EditableTextFilter`] — optional per-character filter
//! - [`SubmitText`] — [`Message`] + [`EntityEvent`] fired on Enter
//!
//! ```ignore
//! use tempera::prelude::*;
//!
//! let id = spawn_text_input(&mut commands, &style, "", "Enter your name…");
//! // React to every edit:
//! commands.add_systems(Update, |q: Query<&EditableText, Changed<EditableText>>| {
//!     for t in &q { info!("value -> {}", t.value()); }
//! });
//! // Or react to Enter:
//! commands.add_systems(Update, |mut r: MessageReader<SubmitText>| {
//!     for e in r.read() { info!("submitted -> {}", e.text); }
//! });
//! ```

use bevy::input_focus::pointer_focus::PointerFocusPlugin;
use bevy::input_focus::{InputDispatchPlugin, InputFocusPlugin};
use bevy::prelude::*;
use bevy::ui_widgets::TextInputPlugin as UpstreamPlugin;

use crate::theme::ThemePlugin;

mod components;
mod spawn;
mod systems;

pub use bevy::text::{
    EditableText, EditableTextFilter, TextCursorStyle, TextEdit, TextReadWriteMode,
};
pub use bevy::ui_widgets::TextInput as BevyTextInput;
pub use components::{SubmitText, TextInput, TextInputPlaceholder, TextInputVariant};
pub use spawn::{
    TextInputHandle, TextInputStyle, spawn_text_input, spawn_text_input_variant,
    spawn_text_input_with_icon,
};

/// Convenience alias for the per-keystroke change-detection pattern.
pub type ValueChange = bevy::ecs::query::Changed<EditableText>;

pub struct TextInputStylePlugin;

impl Plugin for TextInputStylePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<ThemePlugin>() {
            app.add_plugins(ThemePlugin);
        }
        if !app.is_plugin_added::<InputDispatchPlugin>() {
            app.add_plugins(InputDispatchPlugin);
        }
        if !app.is_plugin_added::<InputFocusPlugin>() {
            app.add_plugins(InputFocusPlugin);
        }
        if !app.is_plugin_added::<PointerFocusPlugin>() {
            app.add_plugins(PointerFocusPlugin);
        }
        if !app.is_plugin_added::<UpstreamPlugin>() {
            app.add_plugins(UpstreamPlugin);
        }
        // Owns the SVG asset loader and the `UiSvg` → `ImageNode` step that
        // makes an icon child visible at all.
        if !app.is_plugin_added::<bevy_resvg::plugin::SvgPlugin>() {
            app.add_plugins(bevy_resvg::plugin::SvgPlugin);
        }
        // TextInputPlugin's IME systems read `Res<UiScale>` and `MessageReader<Ime>`,
        // which headless apps without `UiPlugin`/`WindowPlugin` do not insert.
        app.init_resource::<bevy::ui::UiScale>()
            .add_message::<bevy::window::Ime>()
            .add_message::<SubmitText>()
            .add_observer(systems::submit_on_enter);
        // Focus is a third trigger here, alongside interaction and the
        // palette: a border drops back to idle when focus *leaves* it,
        // which is a fact about the resource rather than about the entity
        // that lost it — so it cannot be a query filter either.
        app.add_systems(
            Update,
            (
                systems::repaint_text_input
                    .run_if(
                        crate::repaint_needed::<TextInput>
                            .or_else(resource_changed::<bevy::input_focus::InputFocus>),
                    )
                    .in_set(crate::TemperaSystems::Repaint),
                systems::sync_placeholders.in_set(crate::TemperaSystems::Sync),
            ),
        );
    }
}
