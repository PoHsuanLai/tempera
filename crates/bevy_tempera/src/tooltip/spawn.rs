use bevy::prelude::*;
use bevy::text::{LineBreak, TextLayout};

use super::components::{TooltipArrow, TooltipStyle};
use crate::kbd::KbdChord;
use crate::theme::{
    ColorPalette, FontHandle, Step, ThemeBackgroundColor, ThemeTextColor, Tokens, Typography,
    tokens,
};
use crate::tooltip::{Tooltip, WINDOW_MARGIN, placements};
use bevy::ui_widgets::popover::Popover;

/// Half the diagonal of the rotated square that forms the arrow.
///
/// **Off the spacing scale deliberately.** The arrow is a square rotated 45°,
/// so its edge is `ARROW_SIZE * √2` and exactly half of it protrudes past the
/// popup's border while the other half hides behind it (see `spawn_arrow`).
/// The number is fixed by that geometry and by meeting a 1px border cleanly;
/// 4 or 6 leaves a visible seam. It is not a grid value and must not be
/// snapped to one.
pub(crate) const ARROW_SIZE: f32 = 5.0;

/// The tooltip's own geometry, resolved from the spacing scale.
///
/// Steps 1, 3 and 1 — 6, 12 and 6 at the default base, which is what these
/// were written as before the scale could name them.
pub(crate) struct TooltipMetrics {
    pub corner_radius: f32,
    pub padding_x: f32,
    pub padding_y: f32,
    /// Gap between the tooltip's label and a shortcut chip beside it.
    pub gap_between_label_and_chip: f32,
}

impl TooltipMetrics {
    pub(crate) fn from(tokens: &Tokens) -> Self {
        Self {
            corner_radius: tokens.scale.radius_at(Step::new(1)).get(),
            padding_x: tokens.scale.at(Step::new(3)).get(),
            padding_y: tokens.scale.at(Step::new(1)).get(),
            gap_between_label_and_chip: tokens.scale.at(Step::new(2)).get(),
        }
    }
}

/// Dress the empty popup `bevy_tempera_widgets` spawned: surface, text, shortcut
/// chips and arrow. The popup already has its `Popover`, clip override, z-index
/// and accessibility node; this only adds appearance and the arrow's gap.
pub(crate) fn dress_popup(
    commands: &mut Commands,
    popup: Entity,
    tooltip: &Tooltip,
    style: TooltipStyle,
    palette: &ColorPalette,
    typography: &Typography,
    font: &FontHandle,
    metrics: &TooltipMetrics,
) {
    // shadcn tooltip is inverted: bg-foreground, text-background.
    let text_font = font.text_font(typography.sm);

    let gap = if style.show_arrow {
        ARROW_SIZE + 2.0
    } else {
        4.0
    };

    commands.entity(popup).insert((
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::axes(Val::Px(metrics.padding_x), Val::Px(metrics.padding_y)),
            max_width: Val::Px(style.max_width),
            border_radius: BorderRadius::all(Val::Px(metrics.corner_radius)),
            // Text and shortcut chips in a row (shadcn's
            // `<TooltipContent>Save <Kbd>S</Kbd></...>`).
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(metrics.gap_between_label_and_chip),
            ..default()
        },
        Popover {
            positions: placements(tooltip.position, gap),
            window_margin: WINDOW_MARGIN,
        },
        ThemeBackgroundColor(tokens::FOREGROUND),
    ));

    commands.spawn((
        Text::new(tooltip.text.clone()),
        // The popup is an absolute child of its anchor with no width, so
        // taffy offers the label the *anchor's* width: on a 24px icon button
        // it wrapped one word per line. A tooltip is a short single line;
        // `\n` in the text still breaks. `max_width` stays on the popup box
        // as a cap (see `TooltipStyle::max_width`).
        TextLayout::default().with_linebreak(LineBreak::NoWrap),
        text_font,
        // Inverted, so both ends are tokens: the surface and its text must
        // move together or a palette switch leaves one unreadable.
        ThemeTextColor(tokens::BACKGROUND),
        bevy::picking::Pickable::IGNORE,
        ChildOf(popup),
    ));

    if let Some(chips) = &tooltip.shortcut {
        spawn_kbd_chips_for_tooltip(
            commands,
            popup,
            KbdChord(chips.clone()),
            palette,
            typography,
            font,
        );
    }

    if style.show_arrow {
        // A square rotated 45° so its corner protrudes from the popup edge;
        // half is hidden behind the popup. `position_arrows` places it once
        // `Popover` has chosen a side, so it starts hidden.
        let edge = ARROW_SIZE * std::f32::consts::SQRT_2;
        commands.spawn((
            TooltipArrow,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(edge),
                height: Val::Px(edge),
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                ..default()
            },
            Visibility::Hidden,
            UiTransform::from_rotation(Rot2::FRAC_PI_4),
            ThemeBackgroundColor(tokens::FOREGROUND),
            bevy::picking::Pickable::IGNORE,
            ChildOf(popup),
        ));
    }
}

/// Spawn the kbd chips as children of the tooltip popup.
///
/// The popup paints inverted (`bg-foreground`, `text-background`), so the
/// standard muted-on-default cap reads as a smudge on it — hence
/// [`KbdColors::on_inverted`].
///
/// The *colours* are all that differs. This used to be a full fork of
/// `spawn_kbd` carrying its own geometry, which then drifted (5/1 padding
/// against 6/2) and missed the keycap alignment floor entirely — a tooltip's
/// shortcuts were ragged where the same chord in the keybindings tab was
/// not. Calling the shared spawner is what keeps the two in step.
fn spawn_kbd_chips_for_tooltip(
    commands: &mut Commands,
    parent: Entity,
    chord: crate::kbd::KbdChord,
    palette: &ColorPalette,
    typography: &Typography,
    font: &FontHandle,
) {
    let row = crate::kbd::spawn_kbd_with(
        commands,
        chord,
        crate::kbd::KbdSpec {
            colors: crate::kbd::KbdColors::on_inverted(palette),
            // The popup owns these colours; `repaint_kbd` must not resolve
            // them back to the standard palette.
            repaint: crate::kbd::Repaint::CallerOwns,
        },
        font,
        typography,
    );
    commands
        .entity(row)
        .insert((ChildOf(parent), bevy::picking::Pickable::IGNORE));
}
