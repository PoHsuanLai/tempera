//! The palette's appearance: the highlight colours and the match emphasis.
//! Behaviour (navigation, the query, activation, visibility) is
//! `bevy_tempera_widgets::command`.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::{FontWeight, Underline};
use bevy::ui::Selected;

use super::components::{CommandItem, CommandItemLabel, CommandMatchSpan, MatchRanges};
use crate::theme::{ColorPalette, FontHandle, Typography};

/// Paint items by state: the highlighted (or hovered) item gets `accent` bg
/// and `accent_foreground` text, others get transparent + `foreground`. The
/// highlight is Bevy's [`Selected`]. Cheap — runs every frame on the small
/// item set.
pub(crate) fn repaint_items(
    palette: Res<ColorPalette>,
    mut items: Query<(
        &CommandItem,
        Has<Selected>,
        &Hovered,
        &Children,
        &mut BackgroundColor,
    )>,
    mut labels: Query<(&mut TextColor, Option<&Children>), With<CommandItemLabel>>,
    mut spans: Query<&mut TextColor, (With<TextSpan>, Without<CommandItemLabel>)>,
) {
    for (item, selected, hovered, kids, mut bg) in &mut items {
        let (surface, text) = if item.disabled {
            (Color::NONE, with_alpha(palette.foreground, 0.5))
        } else if selected || hovered.get() {
            (palette.accent, palette.accent_foreground)
        } else {
            (Color::NONE, palette.foreground)
        };
        if bg.0 != surface {
            *bg = BackgroundColor(surface);
        }
        for label in kids.iter() {
            let Ok((mut tc, spans_of)) = labels.get_mut(label) else {
                continue;
            };
            if tc.0 != text {
                tc.0 = text;
            }
            for span in spans_of.into_iter().flat_map(|c| c.iter()) {
                if let Ok(mut tc) = spans.get_mut(span)
                    && tc.0 != text
                {
                    tc.0 = text;
                }
            }
        }
    }
}

/// Draw an item's [`MatchRanges`]: the label's matched pieces are bold.
///
/// With ranges, the label's own text is emptied and it gets one [`TextSpan`]
/// child per piece (matched ones tagged [`CommandMatchSpan`]); without, it is
/// the plain label again. Bold is `FontHandle::bold` when set, else the
/// regular font at weight 700 (which only shows on a variable font), so the
/// matched pieces are also underlined when there is no bold handle.
pub(crate) fn apply_match_emphasis(
    mut commands: Commands,
    typography: Res<Typography>,
    font: Res<FontHandle>,
    changed: Query<Entity, Changed<MatchRanges>>,
    mut removed: RemovedComponents<MatchRanges>,
    items: Query<(&CommandItem, Option<&MatchRanges>, &Children)>,
    mut labels: Query<(&mut Text, &TextColor, Option<&Children>), With<CommandItemLabel>>,
) {
    let targets: Vec<Entity> = changed.iter().chain(removed.read()).collect();
    for item_e in targets {
        let Ok((item, ranges, kids)) = items.get(item_e) else {
            continue;
        };
        let Some(label_e) = kids.iter().find(|k| labels.contains(*k)) else {
            continue;
        };
        let Ok((mut text, color, spans)) = labels.get_mut(label_e) else {
            continue;
        };
        for span in spans.into_iter().flat_map(|c| c.iter()) {
            commands.entity(span).despawn();
        }
        let pieces = ranges.map(|r| r.segments(&item.label)).unwrap_or_default();
        if !pieces.iter().any(|(_, matched)| *matched) {
            text.0 = item.label.clone();
            continue;
        }
        text.0.clear();
        let size = typography.sm;
        for (piece, matched) in pieces {
            let mut font_of = if matched {
                let mut f = font.text_font_bold(size);
                f.weight = FontWeight::BOLD;
                f
            } else {
                font.text_font(size)
            };
            font_of.font_size = bevy::text::FontSize::Px(size);
            let mut span = commands.spawn((
                TextSpan::new(piece),
                font_of,
                TextColor(color.0),
                ChildOf(label_e),
            ));
            if matched {
                span.insert(CommandMatchSpan);
                if font.bold.is_none() {
                    span.insert(Underline);
                }
            }
        }
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    let s = c.to_srgba();
    Color::srgba(s.red, s.green, s.blue, s.alpha * a)
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::command::{Command, CommandItemSpec, CommandSection, CommandStyle, spawn_command};

    fn palette(app: &mut App) -> Entity {
        let p = app
            .world_mut()
            .run_system_once(|mut c: Commands, s: CommandStyle| {
                spawn_command(
                    &mut c,
                    &s,
                    "Search",
                    vec![
                        CommandSection::new("S").item(CommandItemSpec::new("a").label("New File")),
                    ],
                )
            })
            .unwrap();
        app.update();
        p
    }

    fn item(app: &mut App) -> Entity {
        let world = app.world_mut();
        world
            .query_filtered::<Entity, With<CommandItem>>()
            .single(world)
            .unwrap()
    }

    /// The label's `(piece, emphasised)` spans.
    fn pieces(app: &mut App, item: Entity) -> (String, Vec<(String, bool)>) {
        let world = app.world_mut();
        let label = world
            .get::<Children>(item)
            .unwrap()
            .iter()
            .find(|c| world.get::<CommandItemLabel>(*c).is_some())
            .unwrap();
        let root = world.get::<Text>(label).unwrap().0.clone();
        let spans = world
            .get::<Children>(label)
            .map(|c| c.to_vec())
            .unwrap_or_default();
        let spans = spans
            .into_iter()
            .map(|s| {
                (
                    world.get::<TextSpan>(s).unwrap().0.clone(),
                    world.get::<CommandMatchSpan>(s).is_some(),
                )
            })
            .collect();
        (root, spans)
    }

    #[test]
    fn match_ranges_are_drawn_emphasised_and_cleared_again() {
        let mut app = crate::test_support::host_app();
        app.add_plugins(crate::TemperaPlugins);
        app.update();
        let root = palette(&mut app);
        assert!(app.world().get::<Command>(root).is_some());
        let item = item(&mut app);
        assert_eq!(pieces(&mut app, item), ("New File".into(), vec![]));

        app.world_mut()
            .entity_mut(item)
            .insert(MatchRanges(vec![0..1, 4..6]));
        app.update();
        app.update();
        let (root_text, spans) = pieces(&mut app, item);
        assert_eq!(root_text, "");
        assert_eq!(
            spans,
            [
                ("N".to_string(), true),
                ("ew ".to_string(), false),
                ("Fi".to_string(), true),
                ("le".to_string(), false),
            ]
        );

        // The spans follow the row's text colour when the highlight moves.
        let highlighted = app.world().get::<Selected>(item).is_some();
        assert!(highlighted, "first visible item is highlighted");

        app.world_mut().entity_mut(item).remove::<MatchRanges>();
        app.update();
        app.update();
        assert_eq!(pieces(&mut app, item), ("New File".into(), vec![]));
    }
}
