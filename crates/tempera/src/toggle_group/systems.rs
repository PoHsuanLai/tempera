use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{Checked, InteractionDisabled, Pressed};

use super::components::ToggleItem;
use crate::theme::ColorPalette;

/// Repaint toggle items + their text labels based on selection +
/// hover + disabled state. Matches shadcn's toggle-group rules:
///
/// - selected → `accent` bg + `accent_foreground` text
/// - hovered (not selected) → `muted` bg + `muted_foreground` text
/// - idle → transparent bg + `foreground` text
///
/// Unfiltered each frame: `Checked` is a marker that's removed on
/// deselect, and `Changed<T>` doesn't fire on removal — using
/// `RemovedComponents<Checked>` plus a filtered query would split this
/// into two paths. Unfiltered is one scalar comparison per item, cheap.
pub(crate) fn repaint_toggle_items(
    palette: Res<ColorPalette>,
    items: Query<
        (
            Entity,
            Has<Checked>,
            &Hovered,
            Has<Pressed>,
            Has<InteractionDisabled>,
            Option<&Children>,
        ),
        With<ToggleItem>,
    >,
    mut bg: Query<&mut BackgroundColor, With<ToggleItem>>,
    mut text_colors: Query<&mut TextColor, Without<ToggleItem>>,
) {
    for (entity, checked, hovered, pressed, disabled, kids) in &items {
        let alpha = if disabled { 0.5 } else { 1.0 };
        let hovered = !disabled && (hovered.get() || pressed);

        let (surface, text) = if checked {
            (palette.accent, palette.accent_foreground)
        } else if hovered {
            (palette.muted, palette.muted_foreground)
        } else {
            (Color::NONE, palette.foreground)
        };
        let want_bg = with_alpha(surface, alpha);
        if let Ok(mut b) = bg.get_mut(entity)
            && b.0 != want_bg
        {
            *b = BackgroundColor(want_bg);
        }
        if let Some(kids) = kids {
            let want_text = with_alpha(text, alpha);
            for child in kids.iter() {
                if let Ok(mut tc) = text_colors.get_mut(child)
                    && tc.0 != want_text
                {
                    tc.0 = want_text;
                }
            }
        }
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    let s = c.to_srgba();
    Color::srgba(s.red, s.green, s.blue, s.alpha * a)
}
