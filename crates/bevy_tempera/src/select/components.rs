//! Components of the select.
//!
//! The behaviour components (`Select`, `SelectValue`, `SelectOptions`,
//! `SelectOption`, `SelectButton`, `OptionId`, ...) are
//! `bevy_tempera_widgets::select`, re-exported from [`super`]. What is here marks
//! the pieces the paint systems style.

use bevy::prelude::*;

/// Marker on the text child that displays the current selection.
#[derive(Component, Debug, Reflect)]
#[reflect(Component)]
pub struct SelectDisplayText;

/// Marker on the chevron icon child.
#[derive(Component, Debug, Reflect)]
#[reflect(Component)]
pub struct SelectChevron;
