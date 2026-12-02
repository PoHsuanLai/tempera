//! Dialog — centered modal card on a translucent backdrop.
//!
//! Spawn a dialog tree once at startup with [`spawn_dialog`], parent
//! your widgets to the returned `content` entity, and toggle the root's
//! [`Visibility`] to show or hide it. The dialog fires
//! [`DialogDismissed`] when the user clicks the backdrop, clicks the
//! close button, or presses Escape — consumers react to this message
//! and flip visibility (and any app-state) themselves.
//!
//! The split keeps the dialog source-of-truth-agnostic: the "is this
//! open?" flag can live in whatever resource/component already drives
//! your app's state, instead of being hidden inside this module.
//!
//! ```ignore
//! use tempera::dialog::{spawn_dialog, DialogConfig, DialogStyle, DialogDismissed};
//!
//! fn build_settings_dialog(mut commands: Commands, style: DialogStyle) {
//!     let parts = spawn_dialog(
//!         &mut commands,
//!         &style,
//!         DialogConfig::new().title("Settings").size(720.0, 480.0),
//!     );
//!     commands.entity(parts.content).with_children(|p| {
//!         // ... your settings tabs/widgets ...
//!     });
//! }
//!
//! fn react(
//!     mut events: MessageReader<DialogDismissed>,
//!     mut q: Query<&mut Visibility, With<tempera::dialog::Dialog>>,
//! ) {
//!     for ev in events.read() {
//!         if let Ok(mut v) = q.get_mut(ev.dialog) {
//!             *v = Visibility::Hidden;
//!         }
//!     }
//! }
//! ```

use bevy::input_focus::tab_navigation::TabNavigationPlugin;
use bevy::input_focus::{InputDispatchPlugin, InputFocusPlugin};
use bevy::prelude::*;
use bevy::ui_widgets::{DialogPlugin as BevyDialogPlugin, ModalDialogPlugin};

use crate::theme::ThemePlugin;

mod components;
mod messages;
mod spawn;
mod systems;

pub use bevy::ui_widgets::{Dialog as BevyDialog, ModalDialog, ModalDialogBarrier, RequestClose};
pub use components::{
    Dialog, DialogBackdrop, DialogCard, DialogClose, DialogContent, DialogTitle, DialogTitleBar,
};
pub use messages::DialogDismissed;
pub use spawn::{
    CARD_HEIGHT, CARD_PADDING, CARD_RADIUS, CARD_WIDTH, DEFAULT_DIALOG_Z, DialogConfig,
    DialogParts, DialogStyle, TITLE_BAR_HEIGHT, TITLE_BAR_PADDING_X, spawn_dialog,
};

pub struct DialogPlugin;

impl Plugin for DialogPlugin {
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
        if !app.is_plugin_added::<TabNavigationPlugin>() {
            app.add_plugins(TabNavigationPlugin);
        }
        if !app.is_plugin_added::<BevyDialogPlugin>() {
            app.add_plugins(BevyDialogPlugin);
        }
        if !app.is_plugin_added::<ModalDialogPlugin>() {
            app.add_plugins(ModalDialogPlugin);
        }
        // Owns the SVG asset loader and the `UiSvg` → `ImageNode` step that
        // makes an icon child visible at all.
        if !app.is_plugin_added::<bevy_resvg::plugin::SvgPlugin>() {
            app.add_plugins(bevy_resvg::plugin::SvgPlugin);
        }
        app.add_message::<DialogDismissed>()
            .add_observer(systems::on_request_close)
            .add_systems(Update, systems::focus_dialog_on_show)
            .add_systems(
                Update,
                // Unfiltered, but only on the frames the palette moved. See
                // the system's own docs for why staleness cannot live in the
                // query here.
                systems::repaint_dialog_surfaces
                    .run_if(crate::theme::palette_changed)
                    .in_set(crate::TemperaSystems::Repaint),
            );
    }
}
