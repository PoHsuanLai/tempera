use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_tempera_widgets::dropdown::{Dropdown, DropdownButton, DropdownItems};

use crate::button::{ButtonContent, ButtonStyle, ButtonVariant, spawn_button};
use crate::context_menu::MenuItemSpec;

/// The theme slices [`spawn_dropdown`] reads.
#[derive(SystemParam)]
pub struct DropdownStyle<'w> {
    /// Style of the trigger button.
    pub button: ButtonStyle<'w>,
}

/// Spawn a dropdown. Returns the root entity, which wraps the trigger (a styled
/// [`crate::button::Button`]) and, while open, the menu. Clicking the trigger
/// or pressing Enter, Space or an arrow key on it opens a menu of `items`
/// placed against it.
///
/// Activating an item sends
/// [`MenuItemActivated`](crate::context_menu::MenuItemActivated).
pub fn spawn_dropdown(
    commands: &mut Commands,
    style: &DropdownStyle,
    label: impl Into<String>,
    items: Vec<MenuItemSpec>,
) -> Entity {
    // The root is the popup's parent, so `Popover` places the menu against the
    // trigger's box. It is not the button: a press inside a popup that is a
    // child of a Bevy `Button` would activate the button.
    let root = commands
        .spawn((
            Dropdown,
            DropdownItems(items),
            Node::default(),
            Name::new("bevy_tempera::dropdown"),
        ))
        .id();
    let button = spawn_button(
        commands,
        &style.button,
        ButtonContent::text(label),
        ButtonVariant::Ghost,
    );
    commands
        .entity(button)
        .insert((DropdownButton, ChildOf(root)));
    root
}
