//! Command palette — searchable list with keyboard nav.
//!
//! Mirrors shadcn's `<Command>` tree (`Command` → `CommandInput` +
//! `CommandList(CommandGroup(CommandItem...))`), built spec-driven:
//! pass a `Vec<CommandSection>` to [`spawn_command`] and tempera
//! materialises the tree. The text input field is a tempera
//! `TextInputNode` under the hood so all keystrokes flow naturally.
//!
//! ## Wiring
//!
//! ```ignore
//! use bevy_tempera::prelude::*;
//!
//! let palette = spawn_command(
//!     &mut commands,
//!     &command_style,
//!     "Search commands…",
//!     vec![
//!         CommandSection::new("Suggestions")
//!             .item(CommandItemSpec::new("new").label("New File"))
//!             .item(CommandItemSpec::new("open").label("Open…")),
//!         CommandSection::new("Settings")
//!             .item(CommandItemSpec::new("prefs").label("Preferences")),
//!     ],
//! );
//! commands.entity(palette).observe(|on: On<CommandActivated>| {
//!     info!("activated: {}", on.id);
//! });
//! ```
//!
//! ## Behavior
//!
//! The behaviour is `bevy_tempera_widgets::command`; this module is the appearance:
//! the surface, rows, section headers, kbd chips, the highlight and the match
//! emphasis.
//!
//! - Typing in the input fires `ValueChange<String>` (the query) on the
//!   palette. **The palette ships no matcher.** Handle the event and mark items
//!   [`CommandHidden`]; a case-insensitive substring filter is one observer:
//!
//!   ```ignore
//!   commands.entity(palette).observe(
//!       |on: On<ValueChange<String>>, items: Query<(Entity, &CommandItem)>, mut commands: Commands| {
//!           for (e, item) in &items {
//!               if item.label.to_lowercase().contains(&on.value.to_lowercase()) {
//!                   commands.entity(e).remove::<CommandHidden>();
//!               } else {
//!                   commands.entity(e).insert(CommandHidden);
//!               }
//!           }
//!       },
//!   );
//!   ```
//! - An app that matches itself may set [`MatchRanges`] on an item; those
//!   characters of its label are drawn bold.
//! - `ArrowDown` / `ArrowUp` move the highlight over visible items.
//! - `Enter` activates the highlighted item; click also activates.
//! - Groups with no visible item are hidden; when no item is visible the
//!   `CommandEmpty` placeholder is shown.

use bevy::ecs::schedule::common_conditions::any_match_filter;
use bevy::prelude::*;
use bevy::ui::Selected;

use crate::text_input::TextInputStylePlugin;

mod components;
mod spawn;
mod systems;

pub use bevy_tempera_widgets::command::{CommandBehaviorPlugin, CommandSystems};
pub use components::{
    Command, CommandActivated, CommandEmpty, CommandGroup, CommandGroupHeading, CommandHidden,
    CommandInput, CommandInputRow, CommandItem, CommandItemLabel, CommandItemSpec,
    CommandItemSpecExt, CommandList, CommandMatchSpan, CommandQuery, CommandSection, MatchRanges,
};
pub use spawn::{CommandSpec, CommandStyle, spawn_command, spawn_command_with};

/// `MatchRanges` was removed from some item, so its label needs its plain text
/// back (`Changed` cannot see a removal).
fn match_ranges_removed(mut removed: RemovedComponents<MatchRanges>) -> bool {
    removed.read().count() > 0
}

/// The highlight left some item.
fn selected_removed(mut removed: RemovedComponents<Selected>) -> bool {
    removed.read().count() > 0
}

/// Adds the command styling systems.
pub struct CommandStylePlugin;

impl Plugin for CommandStylePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<components::CommandInputRow>();
        app.register_type::<components::CommandGroupHeading>();
        app.register_type::<components::CommandItemLabel>();
        app.register_type::<components::CommandMatchSpan>();
        if !app.is_plugin_added::<TextInputStylePlugin>() {
            app.add_plugins(TextInputStylePlugin);
        }
        if !app.is_plugin_added::<bevy_tempera_widgets::TemperaWidgetsPlugin>() {
            app.add_plugins(bevy_tempera_widgets::TemperaWidgetsPlugin);
        }
        app.add_systems(
            Update,
            (
                systems::apply_match_emphasis
                    .run_if(any_match_filter::<Changed<MatchRanges>>.or_else(match_ranges_removed)),
                systems::repaint_items.run_if(
                    crate::repaint_needed_on::<
                        CommandItem,
                        Or<(
                            Changed<Selected>,
                            Changed<CommandItem>,
                            Changed<MatchRanges>,
                        )>,
                    >
                        .or_else(selected_removed),
                ),
            )
                .chain()
                .in_set(crate::TemperaSystems::Command),
        );
    }
}
