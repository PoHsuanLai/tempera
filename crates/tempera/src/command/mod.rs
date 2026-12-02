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
//! use tempera::prelude::*;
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
//! The behaviour is `tempera_widgets::command`; this module is the appearance:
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

use bevy::prelude::*;

use crate::text_input::TextInputStylePlugin;

mod components;
mod spawn;
mod systems;

pub use components::{
    Command, CommandActivated, CommandEmpty, CommandGroup, CommandGroupHeading, CommandHidden,
    CommandInput, CommandInputRow, CommandItem, CommandItemLabel, CommandItemSpec,
    CommandItemSpecExt, CommandList, CommandMatchSpan, CommandQuery, CommandSection, MatchRanges,
};
pub use spawn::{CommandStyle, spawn_command, spawn_command_with_icon};
pub use tempera_widgets::command::CommandBehaviorPlugin;

pub struct CommandPlugin;

impl Plugin for CommandPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<TextInputStylePlugin>() {
            app.add_plugins(TextInputStylePlugin);
        }
        if !app.is_plugin_added::<tempera_widgets::TemperaWidgetsPlugin>() {
            app.add_plugins(tempera_widgets::TemperaWidgetsPlugin);
        }
        app.add_systems(
            Update,
            (systems::apply_match_emphasis, systems::repaint_items)
                .chain()
                .in_set(crate::TemperaSystems::Command),
        );
    }
}
