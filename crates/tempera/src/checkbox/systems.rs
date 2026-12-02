use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{Checked, InteractionDisabled, Pressed};

use super::components::{CheckGlyph, TemperaCheckbox};
use crate::anim::Transition;
use crate::theme::{ColorPalette, HOVER};

/// Re-target the transition on `Checked` flips. The plugin gates this on
/// `Changed<Checked>` or a removal (`Changed` cannot see the ON→OFF removal).
/// The target is compared before it is written so nothing is marked changed
/// needlessly.
pub(crate) fn retarget_checkbox(
    mut boxes: Query<(Has<Checked>, &mut Transition<f32>), With<TemperaCheckbox>>,
) {
    for (checked, mut transition) in &mut boxes {
        let target = if checked { 1.0 } else { 0.0 };
        if transition.target() != target {
            transition.set_target(target);
        }
    }
}

/// Repaint the box surface (background + border) when state flips.
/// Surface is a snap to match armas; only the checkmark itself
/// animates.
pub(crate) fn repaint_checkbox(
    palette: Res<ColorPalette>,
    boxes: Query<
        (
            Entity,
            Has<Checked>,
            &Hovered,
            Has<Pressed>,
            Has<InteractionDisabled>,
        ),
        With<TemperaCheckbox>,
    >,
    mut bg: Query<&mut BackgroundColor, With<TemperaCheckbox>>,
    mut border: Query<&mut BorderColor, With<TemperaCheckbox>>,
) {
    for (entity, checked, hovered, pressed, disabled) in &boxes {
        let alpha = if disabled { 0.5 } else { 1.0 };
        let hovered = !disabled && (hovered.get() || pressed);

        let fill = if checked {
            with_alpha(palette.primary, alpha)
        } else {
            with_alpha(palette.background, alpha)
        };
        if let Ok(mut bg) = bg.get_mut(entity)
            && bg.0 != fill
        {
            *bg = BackgroundColor(fill);
        }

        let base_edge = if checked {
            palette.primary
        } else {
            palette.input
        };
        let edge = if hovered {
            ColorPalette::step(base_edge, palette.background, HOVER)
        } else {
            base_edge
        };
        let want = BorderColor::all(with_alpha(edge, alpha));
        if let Ok(mut b) = border.get_mut(entity)
            && *b != want
        {
            *b = want;
        }
    }
}

/// Apply scale + alpha to the glyph child from the transition's value.
pub(crate) fn drive_checkbox(
    palette: Res<ColorPalette>,
    boxes: Query<(&Transition<f32>, &Children), (With<TemperaCheckbox>, Changed<Transition<f32>>)>,
    mut glyphs: Query<(&mut Transform, &mut TextColor), With<CheckGlyph>>,
) {
    for (transition, kids) in &boxes {
        let t = transition.value().clamp(0.0, 1.0);
        let scale = t;
        let alpha = (t * 1.5).clamp(0.0, 1.0);
        for child in kids.iter() {
            if let Ok((mut transform, mut color)) = glyphs.get_mut(child) {
                transform.scale = Vec3::splat(scale);
                let mut c = palette.primary_foreground;
                c.set_alpha(alpha);
                color.0 = c;
            }
        }
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    let s = c.to_srgba();
    Color::srgba(s.red, s.green, s.blue, s.alpha * a)
}
