//! Page-strip chip colours.
//!
//! `bevy_tempera_dock` builds the chips and marks the chosen one
//! [`Checked`]; each chip also carries [`Hovered`]. This reads those two and
//! paints. It holds no selection of its own, so a page changed by a keybind or
//! a restored session is painted the same as one chosen by a click.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Checked;
use bevy_resvg::prelude::{SvgColor, UiSvg};
use bevy_tempera_dock::{DockChipSystems, PageChip, PageStrip};

use crate::theme::ColorPalette;

/// Per-strip colour overrides. Optional: a strip without it paints from the
/// palette.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Reflect)]
#[reflect(Component, Default)]
pub struct PageStripStyle {
    /// Fill of the chosen chip. Falls back to `palette.primary`.
    pub selected: Option<Color>,
    /// Fill of the others. Falls back to `palette.muted`.
    pub resting: Option<Color>,
}

/// Colours a chip can take, resolved once per repaint.
struct ChipColors {
    selected_bg: Color,
    resting_bg: Color,
    hovered_bg: Color,
    selected_fg: Color,
    resting_fg: Color,
}

impl ChipColors {
    fn resolve(style: PageStripStyle, palette: &ColorPalette) -> Self {
        let selected_bg = style.selected.unwrap_or(palette.primary);
        let resting_bg = style.resting.unwrap_or(palette.muted);
        Self {
            selected_bg,
            resting_bg,
            // Lift toward the foreground rather than toward white, so the
            // hover reads the same in a light theme as in a dark one.
            hovered_bg: ColorPalette::step(resting_bg, palette.background, HOVER_LIFT),
            selected_fg: palette.primary_foreground,
            resting_fg: palette.muted_foreground,
        }
    }
}

/// How far a hovered chip steps away from its surface.
const HOVER_LIFT: f32 = 0.6;

/// Repaint when the palette or a strip's overrides changed, or a chip appeared,
/// was hovered or un-hovered, gained or lost [`Checked`], or had its content
/// rebuilt (a relabelled page gets a fresh, uncoloured child).
///
/// `Changed<Checked>` cannot see a removal, hence the `RemovedComponents`.
fn chips_need_paint(
    palette: Res<ColorPalette>,
    restyled: Query<(), Changed<PageStripStyle>>,
    touched: Query<
        (),
        (
            With<PageChip>,
            Or<(
                Added<PageChip>,
                Changed<Hovered>,
                Changed<Checked>,
                Changed<Children>,
            )>,
        ),
    >,
    chips: Query<(), With<PageChip>>,
    mut unchecked: RemovedComponents<Checked>,
) -> bool {
    let unchecked = unchecked.read().filter(|e| chips.contains(*e)).count() > 0;
    palette.is_changed() || !restyled.is_empty() || !touched.is_empty() || unchecked
}

/// Paint each chip from its [`Checked`] and [`Hovered`] state. Compares before
/// writing, so a settled strip marks nothing dirty.
fn paint_chips(
    palette: Res<ColorPalette>,
    strips: Query<(&PageStrip, Option<&PageStripStyle>, Option<&Children>)>,
    mut chips: Query<(Entity, &Hovered, Has<Checked>, &mut BackgroundColor), With<PageChip>>,
    icons: Query<Option<&SvgColor>, With<UiSvg>>,
    mut labels: Query<&mut TextColor, With<Text>>,
    children: Query<&Children>,
    mut commands: Commands,
) {
    for (_, style, strip_children) in &strips {
        let Some(strip_children) = strip_children else {
            continue;
        };
        let colors = ChipColors::resolve(style.copied().unwrap_or_default(), &palette);

        for child in strip_children.iter() {
            let Ok((entity, hovered, selected, mut bg)) = chips.get_mut(child) else {
                continue;
            };

            let want_bg = match (selected, hovered.get()) {
                (true, _) => colors.selected_bg,
                (false, true) => colors.hovered_bg,
                (false, false) => colors.resting_bg,
            };
            if bg.0 != want_bg {
                bg.0 = want_bg;
            }

            let want_fg = if selected {
                colors.selected_fg
            } else {
                colors.resting_fg
            };
            // `SvgColor`, never `ImageNode`: `bevy_resvg` owns that component
            // and its insert query skips entities that already have one, so a
            // write here would make the glyph vanish rather than mis-tint.
            //
            // A chip's child is one or the other — an icon if the page has one,
            // else its label — so both arms run over the same children and only
            // one ever matches.
            if let Ok(kids) = children.get(entity) {
                for kid in kids.iter() {
                    if let Ok(current) = icons.get(kid)
                        && current.is_none_or(|c| c.0 != want_fg)
                    {
                        commands.entity(kid).insert(SvgColor(want_fg));
                    }
                    if let Ok(mut color) = labels.get_mut(kid)
                        && color.0 != want_fg
                    {
                        color.0 = want_fg;
                    }
                }
            }
        }
    }
}

pub(super) fn build(app: &mut App) {
    app.add_systems(
        Update,
        paint_chips
            .run_if(chips_need_paint)
            .in_set(crate::TemperaSystems::Repaint)
            .after(DockChipSystems),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_tempera_dock::{ActivePage, Page, PageId, PageLabel, PageOrder, TemperaDockPlugin};

    fn app_labelled(pages: &[(&str, &'static str)]) -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins(TemperaDockPlugin)
            .init_resource::<ColorPalette>();
        build(&mut app);

        let pane = app.world_mut().spawn(ActivePage::none()).id();
        for (index, (id, label)) in pages.iter().enumerate() {
            app.world_mut().spawn((
                Page,
                PageId::from(*id),
                PageLabel(label),
                PageOrder(index as i32 * 10),
                ChildOf(pane),
            ));
        }
        let strip = app.world_mut().spawn((PageStrip(pane), ChildOf(pane))).id();
        app.update();
        (app, pane, strip)
    }

    fn chips(app: &App, strip: Entity) -> Vec<Entity> {
        app.world()
            .get::<Children>(strip)
            .map(|c| c.iter().collect())
            .unwrap_or_default()
    }

    #[test]
    fn a_label_takes_its_colour_from_the_selection() {
        // The label is painted from `Checked`, the same state that tints the
        // fill — so a selected chip's text must follow it. Written because the
        // obvious implementation sets `TextColor` at spawn, which is correct
        // exactly once and then never updates.
        let (mut app, pane, strip) = app_labelled(&[("timeline", "Timeline"), ("mixer", "Mixer")]);
        app.world_mut()
            .entity_mut(pane)
            .insert(ActivePage::at("timeline"));
        app.update();

        let palette = app.world().resource::<ColorPalette>().clone();
        let colors: Vec<Color> = chips(&app, strip)
            .into_iter()
            .filter_map(|chip| {
                let kid = app.world().get::<Children>(chip)?.iter().next()?;
                app.world().get::<TextColor>(kid).map(|c| c.0)
            })
            .collect();

        assert_eq!(colors.len(), 2, "both chips draw a label");
        assert_eq!(colors[0], palette.primary_foreground);
        assert_eq!(colors[1], palette.muted_foreground);
    }

    #[test]
    fn the_chosen_chip_is_painted_apart_from_the_rest() {
        let (mut app, pane, strip) = app_labelled(&[("timeline", "Timeline"), ("mixer", "Mixer")]);
        app.world_mut()
            .entity_mut(pane)
            .insert(ActivePage::at("timeline"));
        app.update();

        let kids = chips(&app, strip);
        let chosen = app.world().get::<BackgroundColor>(kids[0]).unwrap().0;
        let other = app.world().get::<BackgroundColor>(kids[1]).unwrap().0;
        assert_ne!(chosen, other);
    }

    #[test]
    fn moving_the_selection_repaints_both_chips() {
        // The removal half: the chip that *lost* `Checked` must go back to
        // resting, which `Changed<Checked>` alone would never report.
        let (mut app, pane, strip) = app_labelled(&[("a", "A"), ("b", "B")]);
        let palette = app.world().resource::<ColorPalette>().clone();
        app.world_mut().entity_mut(pane).insert(ActivePage::at("a"));
        app.update();
        app.world_mut().entity_mut(pane).insert(ActivePage::at("b"));
        app.update();

        let kids = chips(&app, strip);
        assert_eq!(
            app.world().get::<BackgroundColor>(kids[0]).unwrap().0,
            palette.muted
        );
        assert_eq!(
            app.world().get::<BackgroundColor>(kids[1]).unwrap().0,
            palette.primary
        );
    }

    #[test]
    fn a_strip_override_replaces_the_palette_fill() {
        let (mut app, pane, strip) = app_labelled(&[("a", "A")]);
        app.world_mut().entity_mut(pane).insert(ActivePage::at("a"));
        app.world_mut().entity_mut(strip).insert(PageStripStyle {
            selected: Some(Color::WHITE),
            resting: None,
        });
        app.update();

        let kid = chips(&app, strip)[0];
        assert_eq!(
            app.world().get::<BackgroundColor>(kid).unwrap().0,
            Color::WHITE
        );
    }
}
