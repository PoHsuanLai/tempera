//! Paint systems — position the thumb + fill, retint on hover/disabled.

use bevy::ecs::query::QueryData;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, InteractionDisabled, Pressed};
use bevy::ui_widgets::{Slider, SliderRange, SliderThumb, SliderValue, ValueChange};

use super::components::{SliderFill, SliderSize, SliderTrack};
use crate::theme::{ColorPalette, HOVER};

/// Read-side projection over a slider entity used by paint systems.
#[derive(QueryData)]
pub(crate) struct SliderState {
    value: &'static SliderValue,
    range: &'static SliderRange,
    size: Option<&'static SliderSize>,
}

/// Move the thumb's `left` and stretch the fill to match the current
/// [`SliderValue`] on its parent slider entity.
///
/// **Coordinate space:** Bevy's headless slider does its drag math in
/// **logical** pixels (it divides cursor delta by `UiScale` and the
/// slider width by `inverse_scale_factor`). `Node` field values like
/// `Val::Px` are also logical. But `ComputedNode::size()` returns
/// **physical** pixels. So we must multiply by `inverse_scale_factor`
/// to convert before writing back to `Val::Px` — otherwise on a 2x
/// (Retina) display the thumb visually moves at twice the cursor's
/// speed.
pub(crate) fn reposition_thumb(
    sliders: Query<SliderState, With<Slider>>,
    tracks: Query<(&ComputedNode, &ChildOf), With<SliderTrack>>,
    mut thumbs: Query<(&mut Node, &ChildOf), (With<SliderThumb>, Without<SliderFill>)>,
    mut fills: Query<(&mut Node, &ChildOf), (With<SliderFill>, Without<SliderThumb>)>,
) {
    for (mut node, parent) in &mut thumbs {
        let Ok((track_node, track_parent)) = tracks.get(parent.0) else {
            continue;
        };
        let Ok(state) = sliders.get(track_parent.0) else {
            continue;
        };
        let pos = state.range.thumb_position(state.value.0);
        let size = state.size.copied().unwrap_or_default();
        let track_w_logical = track_node.size().x * track_node.inverse_scale_factor;
        let travel = (track_w_logical - size.thumb_diameter()).max(0.0);
        node.left = Val::Px(pos * travel);
    }

    for (mut node, parent) in &mut fills {
        let Ok((track_node, track_parent)) = tracks.get(parent.0) else {
            continue;
        };
        let Ok(state) = sliders.get(track_parent.0) else {
            continue;
        };
        let pos = state.range.thumb_position(state.value.0);
        let size = state.size.copied().unwrap_or_default();
        let track_w_logical = track_node.size().x * track_node.inverse_scale_factor;
        let travel = (track_w_logical - size.thumb_diameter()).max(0.0);
        let fill_end_px = pos * travel + size.thumb_diameter() * 0.5;
        node.width = Val::Px(fill_end_px);
    }
}

/// Retint the fill + thumb when the slider's hover or disabled state
/// changes. The thumb's border thickness also bumps on hover for a
/// subtle "this is grabbable" cue.
pub(crate) fn repaint_slider(
    palette: Res<ColorPalette>,
    sliders: Query<(Entity, &Hovered, Has<Pressed>, Has<InteractionDisabled>), With<Slider>>,
    children_of: Query<&Children>,
    tracks: Query<&Children, With<SliderTrack>>,
    mut fills: Query<&mut BackgroundColor, (With<SliderFill>, Without<SliderThumb>)>,
    mut thumb_borders: Query<&mut BorderColor, With<SliderThumb>>,
    mut thumb_nodes: Query<&mut Node, With<SliderThumb>>,
) {
    for (slider, hovered, pressed, disabled) in &sliders {
        let hovered = !disabled && (hovered.get() || pressed);
        let Ok(kids) = children_of.get(slider) else {
            continue;
        };
        for child in kids.iter() {
            let Ok(track_kids) = tracks.get(child) else {
                continue;
            };
            for grand in track_kids.iter() {
                let color = if disabled {
                    palette.muted_foreground
                } else if hovered {
                    ColorPalette::step(palette.primary, palette.background, HOVER)
                } else {
                    palette.primary
                };
                if let Ok(mut bg) = fills.get_mut(grand)
                    && bg.0 != color
                {
                    *bg = BackgroundColor(color);
                }
                let want_border = BorderColor::all(color);
                if let Ok(mut border) = thumb_borders.get_mut(grand)
                    && *border != want_border
                {
                    *border = want_border;
                }
                // `Node` especially: bevy_ui gates its taffy upload on
                // `Ref<Node>::is_changed()`, and a `DerefMut` sets that
                // flag whether or not the value moved. Writing this
                // unconditionally would re-upload the thumb every frame.
                let want_edge = UiRect::all(Val::Px(if hovered { 3.0 } else { 2.0 }));
                if let Ok(mut node) = thumb_nodes.get_mut(grand)
                    && node.border != want_edge
                {
                    node.border = want_edge;
                }
            }
        }
    }
}

/// Opt-in observer: apply a `ValueChange<f32>` proposed by a slider to its
/// [`SliderValue`].
///
/// Bevy's `slider_self_update` of the same name inserts `SliderValue` on
/// whatever entity a `ValueChange<f32>` names, and a number field emits that
/// same event, so registering Bevy's would stamp a stray `SliderValue` onto
/// every number field. This one ignores sources that are not sliders. Not
/// registered by tempera; add it yourself or through
/// [`crate::TemperaSelfUpdatePlugin`].
pub fn slider_self_update(
    on: On<ValueChange<f32>>,
    sliders: Query<(), With<Slider>>,
    mut commands: Commands,
) {
    if sliders.contains(on.source) {
        commands.entity(on.source).insert(SliderValue(on.value));
    }
}
