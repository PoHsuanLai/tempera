use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::ComputedNode;
use bevy::ui_widgets::{SelectedTab, Tab};

use super::components::{TabIndicator, Tabs};
use super::spawn::INDICATOR_INSET;
use crate::theme::ColorPalette;

/// Run condition for [`repaint_triggers`]: the palette moved, a strip's
/// selection changed, or a tab was added or hovered.
pub(crate) fn tabs_need_repaint(
    palette: Res<ColorPalette>,
    strips: Query<(), (With<Tabs>, Changed<SelectedTab>)>,
    tabs: Query<(), (With<Tab>, Or<(Changed<Hovered>, Added<Tab>)>)>,
) -> bool {
    palette.is_changed() || !strips.is_empty() || !tabs.is_empty()
}

/// Retint tab text on selection / hover / palette changes.
///
/// One unfiltered pass over every tab. When the selection flips, the
/// *previously* selected tab has to dim and its own components did not change,
/// so the run condition watches the strip's `SelectedTab` (and the palette)
/// too, and the write compares first.
pub(crate) fn repaint_triggers(
    palette: Res<ColorPalette>,
    strips: Query<&SelectedTab, With<Tabs>>,
    tabs: Query<(Entity, &Hovered, &Children, &ChildOf), With<Tab>>,
    mut texts: Query<&mut TextColor>,
) {
    for (tab, hovered, kids, parent) in &tabs {
        let Ok(selected) = strips.get(parent.0) else {
            continue;
        };
        let color = trigger_text_color(&palette, selected.0 == Some(tab), hovered.get());
        for child in kids.iter() {
            if let Ok(mut tc) = texts.get_mut(child)
                && tc.0 != color
            {
                *tc = TextColor(color);
            }
        }
    }
}

fn trigger_text_color(palette: &ColorPalette, is_active: bool, hovered: bool) -> Color {
    if is_active || hovered {
        palette.foreground
    } else {
        palette.muted_foreground
    }
}

/// Move the indicator to the selected tab's measured bounds.
/// Lerps to the target each frame for a smooth slide.
///
/// `ComputedNode::size` returns **physical** pixels (per its docstring,
/// and confirmed empirically: a 113-logical-px trigger reports
/// size=226 on a 2× retina display). We position the indicator with
/// `Val::Px(...)` which is logical, so multiply by
/// `inverse_scale_factor` to convert. Without this, the indicator
/// renders at 2× its intended width and covers the selected tab
/// plus its neighbours.
pub(crate) fn move_indicator(
    time: Res<Time>,
    strips: Query<(&SelectedTab, &Children), With<Tabs>>,
    tabs: Query<&ComputedNode, With<Tab>>,
    mut indicator: Query<(&mut Node, &ChildOf), (With<TabIndicator>, Without<Tab>)>,
) {
    for (mut node, parent) in &mut indicator {
        let Ok((selected, kids)) = strips.get(parent.0) else {
            continue;
        };

        let mut target_left = INDICATOR_INSET;
        let mut target_width = 0.0;
        let mut found = false;
        for child in kids.iter() {
            let Ok(computed) = tabs.get(child) else {
                continue;
            };
            let logical_width = computed.size().x * computed.inverse_scale_factor();
            if selected.0 == Some(child) {
                target_width = logical_width;
                found = true;
            } else if !found {
                target_left += logical_width;
            }
        }

        let alpha = (time.delta_secs() * 12.0).min(1.0);
        let cur_left = match node.left {
            Val::Px(v) => v,
            _ => target_left,
        };
        let cur_width = match node.width {
            Val::Px(v) => v,
            _ => target_width,
        };
        node.left = Val::Px(cur_left + (target_left - cur_left) * alpha);
        node.width = Val::Px(cur_width + (target_width - cur_width) * alpha);
    }
}
