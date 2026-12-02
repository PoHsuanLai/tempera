use bevy::ecs::system::SystemParam;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;

use super::components::{SelectChevron, SelectDisplayText};
use crate::theme::{ColorPalette, FontHandle, Step, StyledNode, Typography};
use bevy_tempera_widgets::select::{
    Select, SelectButton, SelectOption, SelectOptions, SelectValue,
};

/// The theme slices [`spawn_select`] reads.
#[derive(SystemParam)]
pub struct SelectStyle<'w> {
    /// The colour palette.
    pub palette: Res<'w, ColorPalette>,
    /// The font handles.
    pub fonts: Res<'w, FontHandle>,
    /// The type ramp.
    pub typography: Res<'w, Typography>,
}

/// Spawn a select widget. Returns the root entity.
///
/// `options` is a list of `(id, label)` pairs. `selected` is the id of
/// the initially selected option.
pub fn spawn_select(
    commands: &mut Commands,
    style: &SelectStyle,
    options: Vec<SelectOption>,
    selected: &str,
) -> Entity {
    let display_label = options
        .iter()
        .find(|o| o.id == selected)
        .map(|o| o.label.clone())
        .unwrap_or_default();

    // The root is the frame (fill, border, hover) and the popup's parent, so
    // `Popover` places the popup against the whole control. The button inside
    // fills it and is what takes clicks and focus; its sibling the popup must
    // not be inside a Bevy `Button`, or a press in the popup would toggle it.
    let root = commands
        .spawn((
            Select,
            SelectValue(selected.to_string()),
            SelectOptions(options),
            // 24 / 8 / 4 were literals here. The height is step 5 rather than
            // `ControlSize::Sm` (28) deliberately — a select trigger sits
            // inside menu rows, not in a form beside inputs, so it takes the
            // denser figure it always had.
            StyledNode::new().radius(Step::BASE),
            Node {
                width: Val::Px(120.0),
                height: Val::Px(24.0),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.06)),
            BorderColor::all(style.palette.border),
            Hovered::default(),
            crate::cursor::pointer(),
            Name::new("bevy_tempera::select"),
        ))
        .id();

    let button = commands
        .spawn((
            SelectButton,
            StyledNode::new().padding_x(Step::new(2)),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            Name::new("bevy_tempera::select::button"),
            ChildOf(root),
        ))
        .id();

    commands.spawn((
        SelectDisplayText,
        Text::new(display_label),
        style.fonts.text_font(style.typography.xs),
        TextColor(style.palette.foreground),
        bevy::picking::Pickable::IGNORE,
        ChildOf(button),
    ));

    commands.spawn((
        SelectChevron,
        Text::new("⌄"),
        style.fonts.text_font(style.typography.base),
        TextColor(style.palette.muted_foreground),
        bevy::picking::Pickable::IGNORE,
        Node {
            margin: UiRect::bottom(Val::Px(2.0)),
            ..default()
        },
        ChildOf(button),
    ));

    root
}
