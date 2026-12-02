//! Progress bar.
//!
//! ## Composition
//!
//! - [`Progress`] — root marker (the track)
//! - [`ProgressValue`] — current value in `0.0..=1.0`
//! - [`ProgressFill`] — child marker for the filled portion
//!
//! Mutate `ProgressValue` to update the bar; the paint system stretches
//! the fill child accordingly.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::theme::{ColorPalette, Metrics, Step, ThemeBackgroundColor, tokens};

/// Marker on a progress bar's track.
#[derive(Component, Default, Debug, Reflect)]
#[reflect(Component)]
pub struct Progress;

/// Current value, clamped to `0.0..=1.0`.
#[derive(Component, Clone, Copy, Debug, Reflect)]
#[reflect(Component)]
pub struct ProgressValue(pub f32);

impl Default for ProgressValue {
    fn default() -> Self {
        Self(0.0)
    }
}

/// Marker on the bar's fill child.
#[derive(Component, Default, Debug, Reflect)]
#[reflect(Component)]
pub struct ProgressFill;

/// The theme slices [`spawn_progress`] reads.
#[derive(SystemParam)]
pub struct ProgressStyle<'w> {
    /// The colour palette.
    pub palette: Res<'w, ColorPalette>,
    /// Control geometry from the theme.
    pub metrics: Metrics<'w>,
}

/// Spawn a progress bar of `width` logical pixels, initially at `value`.
pub fn spawn_progress(
    commands: &mut Commands,
    style: &ProgressStyle,
    width: f32,
    value: f32,
) -> Entity {
    // Step 2 on the spacing scale — 8 at the default base.
    let height = style.metrics.gap(Step::new(2)).get();
    let id = commands
        .spawn((
            Progress,
            ProgressValue(value.clamp(0.0, 1.0)),
            Node {
                width: Val::Px(width),
                height: Val::Px(height),
                border_radius: BorderRadius::all(Val::Px(height * 0.5)),
                ..default()
            },
            ThemeBackgroundColor(tokens::MUTED),
            Name::new("bevy_tempera::progress"),
        ))
        .id();

    commands.spawn((
        ProgressFill,
        Node {
            width: Val::Percent(value.clamp(0.0, 1.0) * 100.0),
            height: Val::Percent(100.0),
            border_radius: BorderRadius::all(Val::Px(height * 0.5)),
            ..default()
        },
        ThemeBackgroundColor(tokens::PRIMARY),
        ChildOf(id),
    ));

    id
}

/// Resize the fill to match the value.
///
/// The track and fill colours are `ThemeBackgroundColor` tokens, so this is the widget's
/// only system.
fn resize_progress_fill(
    bars: Query<(&ProgressValue, &Children), (With<Progress>, Changed<ProgressValue>)>,
    mut fills: Query<&mut Node, With<ProgressFill>>,
) {
    for (value, kids) in &bars {
        let pct = Val::Percent(value.0.clamp(0.0, 1.0) * 100.0);
        for child in kids.iter() {
            // Compared, not merely written: bevy_ui gates its taffy upload
            // on `Ref<Node>::is_changed()`, and a `DerefMut` sets that flag
            // whether or not the value moved. A bar re-told the same value
            // would otherwise re-upload on every telling.
            if let Ok(mut node) = fills.get_mut(child)
                && node.width != pct
            {
                node.width = pct;
            }
        }
    }
}

/// Adds the progress styling systems.
pub struct ProgressStylePlugin;

impl Plugin for ProgressStylePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Progress>();
        app.register_type::<ProgressValue>();
        app.register_type::<ProgressFill>();
        app.add_systems(
            Update,
            resize_progress_fill.in_set(crate::TemperaSystems::Sync),
        );
    }
}
