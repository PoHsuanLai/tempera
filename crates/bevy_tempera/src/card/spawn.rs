//! Spawn helper, tokens, and the `CardStyle` bundle.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::Checked;
use bevy_resvg::prelude::SvgAsset;

use super::components::{CardChevron, CardTitle};
use crate::theme::{
    ColorPalette, ControlSize, FontHandle, Step, StyledNode, ThemeBackgroundColor, ThemeTextColor,
    Typography, tokens,
};
use bevy_tempera_widgets::card::{Card, CardBody, CardHeader};

/// Sizing and art for [`Card`]s.
#[derive(Resource, Clone, Debug, Default, Reflect)]
#[reflect(Resource)]
pub struct CardTokens {
    /// Chevron pointing down — the body is showing.
    pub chevron_expanded: Option<Handle<SvgAsset>>,
    /// Chevron pointing right — the body is hidden.
    pub chevron_collapsed: Option<Handle<SvgAsset>>,
}

/// The slice of theme tokens a card reads *at spawn*.
///
/// Colour and type only — geometry is applied by `apply_card_metrics` and
/// deliberately absent here. If a `Metrics` reappears in this bundle, some
/// size has drifted back into the spawn path.
#[derive(SystemParam)]
pub struct CardStyle<'w> {
    /// The colour palette.
    pub palette: Res<'w, ColorPalette>,
    /// The type ramp.
    pub typography: Res<'w, Typography>,
    /// The font handles.
    pub font: Res<'w, FontHandle>,
}

/// The two entities a caller needs after spawning.
#[derive(Clone, Copy, Debug)]
pub struct CardParts {
    /// The card root. Parent the card's own observers here.
    pub card: Entity,
    /// The header: a Bevy `Checkbox`, `Checked` while the card is expanded.
    /// Observe its `ValueChange<bool>` here.
    pub header: Entity,
    /// The body. Parent content into this.
    pub body: Entity,
}

/// Spawn a titled card with a collapsible body.
///
/// The header is a Bevy `Checkbox` (`Checked` = expanded). A click proposes
/// `ValueChange<bool>` and changes nothing; the app writes `Checked`, or adds
/// `checkbox_self_update` (part of `TemperaSelfUpdatePlugin`). The body's
/// `Display` and the chevron follow `Checked`. Content goes into
/// [`CardParts::body`].
///
/// ```ignore
/// let parts = spawn_card(&mut commands, &style, parent, "Transport", true);
/// commands.entity(parts.body).with_children(|b| { /* … */ });
/// ```
pub fn spawn_card(
    commands: &mut Commands,
    style: &CardStyle,
    parent: Entity,
    title: impl Into<String>,
    expanded: bool,
) -> CardParts {
    // `Node` carries structure — flex direction, 100% widths — and
    // `StyledNode` *declares* the theme-derived half. One system in the
    // theme crate resolves every declaration, so a card already on screen
    // follows a base or density change instead of keeping the geometry it
    // was born with, and this widget writes no geometry system of its own.
    let card = commands
        .spawn((
            Card,
            StyledNode::new()
                .padding_x(Step::new(2))
                .padding_y(Step::BASE)
                .radius(Step::new(1)),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            // `card` rather than `background`: a card sits *on* the surface
            // behind it, and reading the same token as that surface would
            // make its edges invisible.
            ThemeBackgroundColor(tokens::CARD),
            ChildOf(parent),
            Name::new("bevy_tempera::card"),
        ))
        .id();

    let header = commands
        .spawn((
            CardHeader,
            StyledNode::new().height(ControlSize::Sm),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            crate::cursor::pointer(),
            ChildOf(card),
        ))
        .id();

    commands.spawn((
        CardTitle,
        Text::new(title.into()),
        style.font.text_font_bold(style.typography.sm),
        ThemeTextColor(tokens::FOREGROUND),
        bevy::picking::Pickable::IGNORE,
        ChildOf(header),
    ));

    // Spawned without an `ImageNode`: the art is a token the host supplies,
    // and it may not be loaded yet. Reserving the box here keeps the title
    // from shifting when the handle arrives — the same reason `tree_row`
    // reserves its chevron slot.
    commands.spawn((
        CardChevron,
        StyledNode::new().square(Step::new(3)),
        Node::default(),
        bevy::picking::Pickable::IGNORE,
        ChildOf(header),
    ));

    let body = commands
        .spawn((
            CardBody,
            StyledNode::new().row_gap(Step::new(2)),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                display: if expanded {
                    Display::Flex
                } else {
                    Display::None
                },
                ..default()
            },
            ChildOf(card),
        ))
        .id();

    if expanded {
        commands.entity(header).insert(Checked);
    }

    CardParts { card, header, body }
}
