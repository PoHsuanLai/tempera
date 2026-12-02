//! Select — a dropdown value picker.
//!
//! Shadcn-style select: a trigger showing the current value and a chevron,
//! which opens a popup list of options with the current one selected. The
//! behaviour is `bevy_tempera_widgets::select`, built on Bevy's `MenuButton`,
//! `MenuPopup` and `ListBox` the way `bevy_feathers` builds its select; this
//! module is the appearance: the trigger, the popup surface, the rows and the
//! highlight.
//!
//! Picking a new option proposes it: the select fires `ValueChange<String>`
//! (the option id, `is_final = true`) on its entity and leaves [`SelectValue`]
//! alone. The app writes the new value, or opts in to [`select_self_update`]
//! (also added by [`crate::TemperaSelfUpdatePlugin`]). The display text follows
//! [`SelectValue`] whoever writes it.
//!
//! Click or Enter opens it; Arrow Up/Down, Home and End move through the
//! options, Enter or Space picks, Escape closes. The popup is a child of the
//! select, so Bevy's `Popover` places it below (above at the render target's
//! edge) and it is not clipped by an ancestor.
//!
//! ## Spawning
//!
//! ```ignore
//! use bevy_tempera::select::{spawn_select, SelectOption, SelectStyle};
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

use crate::context_menu::ContextMenuStylePlugin;

mod components;
mod spawn;
mod systems;

pub use bevy::ui_widgets::ValueChange;
pub use bevy_tempera_widgets::select::{
    OptionId, Select, SelectButton, SelectListBox, SelectOption, SelectOptions, SelectPopup,
    SelectPopupOpened, SelectValue, select_placements, select_self_update,
};
pub use components::{SelectChevron, SelectDisplayText};
pub use spawn::{SelectStyle, spawn_select};

/// Adds the select styling systems.
pub struct SelectStylePlugin;

impl Plugin for SelectStylePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<components::SelectDisplayText>();
        app.register_type::<components::SelectChevron>();
        info!("[SelectStylePlugin] registering");
        // The menu surface chrome, its tokens and its theme repaint are the
        // context menu's; `ContextMenuStylePlugin` adds the behaviour plugin too.
        if !app.is_plugin_added::<ContextMenuStylePlugin>() {
            app.add_plugins(ContextMenuStylePlugin);
        }
        app.add_observer(systems::dress_popup).add_systems(
            Update,
            (
                systems::sync_display_text.in_set(crate::TemperaSystems::Sync),
                systems::paint_option_highlight.in_set(crate::TemperaSystems::ContextMenu),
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
