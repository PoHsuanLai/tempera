//! Divider hover tint.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy_tempera_dock::Divider;

use crate::theme::ColorPalette;

/// The divider's hover colour.
///
/// One resource rather than per-divider components: a dock with two divider
/// styles is a dock with a design problem. The grab width is
/// `bevy_tempera_dock::DividerThickness`.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default, Reflect)]
#[reflect(Resource, Default)]
pub struct DividerStyle {
    /// Painted while hovered. `None` steps the palette's border colour away
    /// from the background ([`hover_tint`]). Dividers rest invisible, which is
    /// the right default over a 3D viewport.
    pub hover: Option<Color>,
}

/// An explicit tint wins; otherwise step the palette's border colour away from
/// the surface it is drawn on, enough to read as a seam.
///
/// The surface is `background`: a divider separates panels, and what it has to
/// stand out against is the shell behind them.
///
/// # Why this is not [`HOVER`](crate::theme::HOVER)
///
/// Every other hover in tempera moves a colour the user can already see, and
/// answers "is this visibly different from a moment ago" — 0.08 is that
/// answer, shared by the button, the input, the checkbox, the switch and the
/// slider.
///
/// A divider rests at [`Color::NONE`]. It is not moving a visible colour; it
/// is *appearing*, and the question is "can this be seen at all against the
/// panels beside it". Those are different questions, and the second one wants
/// a bigger number — 0.08 off `border` produces a seam that is technically
/// present and practically invisible on a hairline 8px wide.
///
/// So the divergence is deliberate and stays.
const DIVIDER_TINT: f32 = 0.15;

/// The colour a hovered divider takes.
pub fn hover_tint(style: &DividerStyle, palette: &ColorPalette) -> Color {
    style
        .hover
        .unwrap_or_else(|| ColorPalette::step(palette.border, palette.background, DIVIDER_TINT))
}

fn dividers_need_paint(
    palette: Res<ColorPalette>,
    style: Res<DividerStyle>,
    touched: Query<(), (With<Divider>, Changed<Hovered>)>,
) -> bool {
    palette.is_changed() || style.is_changed() || !touched.is_empty()
}

/// Tint hovered dividers, clear the rest. Compares before writing.
fn paint_dividers(
    style: Res<DividerStyle>,
    palette: Res<ColorPalette>,
    mut dividers: Query<(&Hovered, &mut BackgroundColor), With<Divider>>,
) {
    let tint = hover_tint(&style, &palette);
    for (hovered, mut bg) in &mut dividers {
        let want = if hovered.get() { tint } else { Color::NONE };
        if bg.0 != want {
            bg.0 = want;
        }
    }
}

pub(super) fn build(app: &mut App) {
    app.add_systems(
        Update,
        paint_dividers
            .run_if(dividers_need_paint)
            .in_set(crate::TemperaSystems::Repaint),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_explicit_tint_wins_over_the_palette() {
        let style = DividerStyle {
            hover: Some(Color::WHITE),
        };
        assert_eq!(hover_tint(&style, &ColorPalette::default()), Color::WHITE);
    }

    #[test]
    fn without_an_override_the_tint_steps_off_the_background() {
        let palette = ColorPalette::default();
        let tint = hover_tint(&DividerStyle::default(), &palette);
        assert_ne!(tint, Color::NONE);
        assert_ne!(tint, palette.background);
    }

    #[test]
    fn hovering_tints_and_leaving_clears() {
        let mut app = App::new();
        app.init_resource::<ColorPalette>()
            .init_resource::<DividerStyle>()
            .add_systems(Update, paint_dividers.run_if(dividers_need_paint));
        let divider = app
            .world_mut()
            .spawn((Divider, BackgroundColor(Color::NONE)))
            .id();
        app.update();
        assert_eq!(
            app.world().get::<BackgroundColor>(divider).unwrap().0,
            Color::NONE
        );

        app.world_mut().entity_mut(divider).insert(Hovered(true));
        app.update();
        let tint = hover_tint(&DividerStyle::default(), &ColorPalette::default());
        assert_eq!(app.world().get::<BackgroundColor>(divider).unwrap().0, tint);

        app.world_mut().entity_mut(divider).insert(Hovered(false));
        app.update();
        assert_eq!(
            app.world().get::<BackgroundColor>(divider).unwrap().0,
            Color::NONE
        );
    }
}
