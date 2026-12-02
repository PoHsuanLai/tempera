//! Separator — a 1px line in the theme's `border` color.
//!
//! Inserts no behavior. The whole widget is a styled Node.

use bevy::prelude::*;

use crate::theme::{ThemeBackgroundColor, tokens};

/// Orientation of a separator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SeparatorAxis {
    /// A horizontal rule.
    #[default]
    Horizontal,
    /// A vertical rule.
    Vertical,
}

/// Spawn a separator. `length` is the long edge in logical pixels;
/// the short edge is 1px. Pass `None` for `length` to stretch to the
/// parent (100%).
pub fn spawn_separator(
    commands: &mut Commands,
    axis: SeparatorAxis,
    length: Option<f32>,
) -> Entity {
    let (w, h) = match axis {
        SeparatorAxis::Horizontal => (length.map_or(Val::Percent(100.0), Val::Px), Val::Px(1.0)),
        SeparatorAxis::Vertical => (Val::Px(1.0), length.map_or(Val::Percent(100.0), Val::Px)),
    };
    commands
        .spawn((
            Node {
                width: w,
                height: h,
                ..default()
            },
            Separator,
            ThemeBackgroundColor(tokens::BORDER),
            Name::new("bevy_tempera::separator"),
        ))
        .id()
}

/// Marker on a spawned separator, so its rule can be repainted.
#[derive(Component, Default, Debug, Reflect)]
#[reflect(Component)]
pub struct Separator;

/// Adds the separator styling systems.
pub struct SeparatorStylePlugin;

impl Plugin for SeparatorStylePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Separator>();
    }
}
