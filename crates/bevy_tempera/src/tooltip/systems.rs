use bevy::prelude::*;
use bevy::ui::ComputedNode;

use super::components::{TooltipArrow, TooltipStyle};
use super::spawn::{ARROW_SIZE, TooltipMetrics, dress_popup};
use crate::theme::{ColorPalette, FontHandle, Tokens, Typography};
use crate::tooltip::{Tooltip, TooltipOpened, TooltipPopup, TooltipPosition, TooltipSide};

/// A popup was opened by `bevy_tempera_widgets`; give it its appearance. Reads the
/// anchor's `Tooltip` now, so a shortcut resolved earlier this frame shows.
pub(crate) fn dress_opened(
    on: On<TooltipOpened>,
    tooltips: Query<(&Tooltip, Option<&TooltipStyle>)>,
    palette: Res<ColorPalette>,
    typography: Res<Typography>,
    font: Res<FontHandle>,
    tokens: Res<Tokens>,
    mut commands: Commands,
) {
    let Ok((tooltip, style)) = tooltips.get(on.anchor) else {
        return;
    };
    dress_popup(
        &mut commands,
        on.popup,
        tooltip,
        style.copied().unwrap_or_default(),
        &palette,
        &typography,
        &font,
        &TooltipMetrics::from(&tokens),
    );
}

/// Point each arrow at the anchor. Runs before layout, from the side that
/// `bevy_tempera_widgets` resolved after the previous layout, so an arrow is shown
/// only once its side is known.
pub(crate) fn position_arrows(
    popups: Query<(Option<&TooltipSide>, &ComputedNode), With<TooltipPopup>>,
    mut arrows: Query<(&ChildOf, &mut Node, &mut Visibility), With<TooltipArrow>>,
) {
    for (child_of, mut node, mut visibility) in &mut arrows {
        let Ok((side, popup_node)) = popups.get(child_of.0) else {
            continue;
        };
        let Some(&TooltipSide(side)) = side else {
            continue;
        };
        let size = popup_node.size() * popup_node.inverse_scale_factor();
        let (x, y) = arrow_offset(side, size);
        if node.left != Val::Px(x) {
            node.left = Val::Px(x);
        }
        if node.top != Val::Px(y) {
            node.top = Val::Px(y);
        }
        if *visibility == Visibility::Hidden {
            *visibility = Visibility::Inherited;
        }
    }
}

/// Pixel offset (left, top) of the diamond-rotated arrow child within the
/// popup. The arrow is a square of edge `ARROW_SIZE * √2` rotated 45° via
/// `UiTransform`, so its visible corner protrudes `ARROW_SIZE` past the popup
/// edge while the back half hides behind the popup. Rotation pivots around the
/// rect's centre, so `left/top = centre - edge/2`.
pub(crate) fn arrow_offset(position: TooltipPosition, popup_size: Vec2) -> (f32, f32) {
    let half = ARROW_SIZE * std::f32::consts::SQRT_2 * 0.5;
    match position {
        TooltipPosition::Top => (popup_size.x * 0.5 - half, popup_size.y - half),
        TooltipPosition::Bottom => (popup_size.x * 0.5 - half, -half),
        TooltipPosition::Left => (popup_size.x - half, popup_size.y * 0.5 - half),
        TooltipPosition::Right => (-half, popup_size.y * 0.5 - half),
        TooltipPosition::Auto => (0.0, 0.0),
    }
}
