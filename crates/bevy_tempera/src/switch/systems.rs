use bevy::ecs::query::QueryData;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{Checked, InteractionDisabled, Pressed};

use super::components::{Switch, SwitchSize, SwitchThumb};
use crate::anim::Transition;
use crate::theme::{ColorPalette, HOVER};

/// Set the transition target whenever `Checked` flips. The thumb position is
/// read from it by [`drive_switch`].
///
/// Gated by the plugin on `Changed<Checked>` or a removal: `Checked` is a
/// marker removed on toggle-off, which `Changed<T>` cannot see. The target is
/// compared before it is written, so an unchanged switch is never marked
/// changed.
pub(crate) fn retarget_switch(
    mut switches: Query<(Has<Checked>, &mut Transition<f32>), With<Switch>>,
) {
    for (checked, mut transition) in &mut switches {
        let target = if checked { 1.0 } else { 0.0 };
        if transition.target() != target {
            transition.set_target(target);
        }
    }
}

/// Repaint switch track + thumb colors when hover / disabled / checked
/// changes. The thumb color flips between `foreground` (contrasts the
/// `muted` OFF-track) and `primary_foreground` (contrasts the `primary`
/// ON-track) so the thumb never blends into the track. Color changes
/// are snaps — only the thumb position springs.
pub(crate) fn repaint_switch_track(
    palette: Res<ColorPalette>,
    switches: Query<
        (
            Entity,
            Has<Checked>,
            &Hovered,
            Has<Pressed>,
            Has<InteractionDisabled>,
            &Children,
        ),
        With<Switch>,
    >,
    mut track_bg: Query<&mut BackgroundColor, (With<Switch>, Without<SwitchThumb>)>,
    mut thumb_bg: Query<&mut BackgroundColor, (With<SwitchThumb>, Without<Switch>)>,
) {
    for (entity, checked, hovered, pressed, disabled, kids) in &switches {
        let alpha = if disabled { 0.5 } else { 1.0 };
        let hovered = !disabled && (hovered.get() || pressed);
        let base = if checked {
            palette.primary
        } else {
            palette.muted
        };
        let fill = if hovered {
            ColorPalette::step(base, palette.background, HOVER)
        } else {
            base
        };
        let track = with_alpha(fill, alpha);
        if let Ok(mut b) = track_bg.get_mut(entity)
            && b.0 != track
        {
            *b = BackgroundColor(track);
        }
        let thumb_color = if checked {
            palette.primary_foreground
        } else {
            palette.foreground
        };
        let thumb = with_alpha(thumb_color, alpha);
        for child in kids.iter() {
            if let Ok(mut b) = thumb_bg.get_mut(child)
                && b.0 != thumb
            {
                *b = BackgroundColor(thumb);
            }
        }
    }
}

/// What [`drive_switch`] reads off each switch.
#[derive(QueryData)]
pub(crate) struct SwitchDriveQuery {
    transition: &'static Transition<f32>,
    size: Option<&'static SwitchSize>,
    children: &'static Children,
}

/// Write the thumb position from the transition's value. Runs only for
/// switches whose transition changed (the plugin gates it the same way).
pub(crate) fn drive_switch(
    switches: Query<SwitchDriveQuery, (With<Switch>, Changed<Transition<f32>>)>,
    mut thumbs: Query<&mut Node, With<SwitchThumb>>,
) {
    for sw in &switches {
        let size = sw.size.copied().unwrap_or_default();
        let t = sw.transition.value().clamp(0.0, 1.0);
        let thumb_left = Val::Px(SwitchSize::INSET + t * size.thumb_travel());
        for child in sw.children.iter() {
            if let Ok(mut node) = thumbs.get_mut(child)
                && node.left != thumb_left
            {
                node.left = thumb_left;
            }
        }
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    let s = c.to_srgba();
    Color::srgba(s.red, s.green, s.blue, s.alpha * a)
}
