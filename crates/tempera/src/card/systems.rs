//! Mirror the header's `Checked` onto the chevron's art. (The body's `Display`
//! is `tempera_widgets::card`'s.)

use bevy::prelude::*;
use bevy_resvg::prelude::{SvgColor, UiSvg};

use super::components::CardChevron;
use super::spawn::CardTokens;
use crate::theme::ColorPalette;
use bevy::ui::Checked;
use tempera_widgets::card::CardHeader;

/// Point each chevron the way its card is facing, and tint it.
///
/// A chevron is a child of its header, so the header's `Checked` is one parent
/// hop away.
/// Both the art and the tint are *declared* here — `UiSvg` for which glyph,
/// `SvgColor` for what colour — and `bevy_resvg` applies them to the
/// `ImageNode` it owns. The slot is still reserved at spawn without art, so
/// the title does not shift sideways when the handle lands.
pub(crate) fn apply_card_chevron(
    tokens: Res<CardTokens>,
    palette: Res<ColorPalette>,
    open: Query<Has<Checked>, With<CardHeader>>,
    chevrons: Query<(Entity, &ChildOf, Option<&UiSvg>, Option<&SvgColor>), With<CardChevron>>,
    mut commands: Commands,
) {
    for (entity, parent, current_art, current_tint) in &chevrons {
        let Ok(expanded) = open.get(parent.0) else {
            continue;
        };
        let art = if expanded {
            tokens.chevron_expanded.as_ref()
        } else {
            tokens.chevron_collapsed.as_ref()
        };
        let Some(handle) = art else { continue };

        // Write only on a change: `bevy_resvg` re-renders on `Changed<UiSvg>`
        // and re-tints on `Changed<SvgColor>`, so an unconditional insert
        // would rasterise every chevron every frame.
        if current_art.is_none_or(|c| c.0 != *handle) {
            commands.entity(entity).insert(UiSvg(handle.clone()));
        }
        if current_tint.is_none_or(|c| c.0 != palette.muted_foreground) {
            commands
                .entity(entity)
                .insert(SvgColor(palette.muted_foreground));
        }
    }
}

/// Repaint a card's surface and its title.
///
/// The title takes `foreground`, which inverts between palettes — so a card
/// built in one theme and viewed in another showed a blank header rather than
/// a mistinted one.
pub(crate) fn repaint_cards(
    palette: Res<crate::theme::ColorPalette>,
    mut cards: Query<&mut BackgroundColor, With<super::Card>>,
    mut titles: Query<&mut TextColor, With<super::CardTitle>>,
) {
    for mut bg in &mut cards {
        // `card` rather than `background`, matching the spawn site: a card
        // sits *on* the surface behind it.
        if bg.0 != palette.card {
            bg.0 = palette.card;
        }
    }
    for mut color in &mut titles {
        if color.0 != palette.foreground {
            color.0 = palette.foreground;
        }
    }
}
