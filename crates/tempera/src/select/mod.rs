//! Select — a dropdown value picker.
//!
//! Shadcn-style select: a trigger button showing the current value +
//! chevron, which opens a context-menu popup listing all options. The
//! selected item is marked with a checkmark. Picking a new option
//! proposes it: the select fires `ValueChange<String>` (the option id,
//! `is_final = true`) on its entity and leaves [`SelectValue`] alone. The app
//! writes the new value, or opts in to [`select_self_update`] (also added by
//! [`crate::TemperaSelfUpdatePlugin`]). The display text follows
//! [`SelectValue`] whoever writes it.
//!
//! ## Spawning
//!
//! ```ignore
//! use tempera::select::{spawn_select, SelectOption, SelectStyle};
//!
//! let options = vec![
//!     SelectOption { id: "master".into(), label: "Master".into() },
//!     SelectOption { id: "bus_a".into(), label: "Bus A".into() },
//! ];
//! let id = spawn_select(&mut commands, &style, options, "master");
//! commands.entity(id).observe(|on: On<ValueChange<String>>, mut q: Query<&mut SelectValue>| {
//!     if let Ok(mut value) = q.get_mut(on.source) {
//!         value.0 = on.value.clone();
//!     }
//! });
//! ```

use bevy::prelude::*;

use crate::context_menu::ContextMenuPlugin;

mod components;
mod spawn;
mod systems;

pub use bevy::ui_widgets::ValueChange;
pub use components::{
    Select, SelectChevron, SelectDisplayText, SelectOption, SelectOptions, SelectValue,
};
pub use spawn::{SelectStyle, spawn_select};
pub use systems::select_self_update;

pub struct SelectPlugin;

impl Plugin for SelectPlugin {
    fn build(&self, app: &mut App) {
        info!("[SelectPlugin] registering");
        if !app.is_plugin_added::<ContextMenuPlugin>() {
            app.add_plugins(ContextMenuPlugin);
        }
        app.add_observer(systems::open_on_click).add_systems(
            Update,
            (
                systems::on_menu_item_activated,
                systems::sync_display_text.in_set(crate::TemperaSystems::Sync),
                systems::paint_select_hover
                    .run_if(
                        crate::repaint_needed::<Select>
                            .or_else(resource_changed::<crate::menu_tokens::MenuTokens>),
                    )
                    .in_set(crate::TemperaSystems::Repaint),
            ),
        );
    }
}
