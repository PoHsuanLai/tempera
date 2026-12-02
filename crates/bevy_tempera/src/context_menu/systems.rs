//! Dress the menu levels `bevy_tempera_widgets` spawns.
//!
//! Behaviour (open at a point, `Popover` placement, dismissal, submenus,
//! activation, accessibility) is `bevy_tempera_widgets::menu`. It spawns an empty
//! popup and fires [`MenuLevelOpened`]; this module gives it a surface and
//! rows. Nothing here positions anything.

use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy_tempera_widgets::menu::{
    MenuItemSpec, MenuLevelOpened, TemperaMenuItem, insert_item_behavior,
};

use super::components::{
    DestructiveRow, MenuItemLabel, MenuItemMutedText, MenuPopoverSurface, MenuSeparator,
};
use crate::menu_tokens::MenuStyle;

/// Padding between a menu's surface edge and its rows.
const SURFACE_PADDING: f32 = 4.0;

/// React to a menu level opening: give its popup a surface and spawn its rows.
pub fn dress_level(on: On<MenuLevelOpened>, mut commands: Commands, style: MenuStyle) {
    dress_popup(&mut commands, on.popup, &on.items, &style);
}

/// Give a menu popup its surface and spawn its rows. Shared with the dropdown,
/// whose popup is a menu level of the same look.
pub(crate) fn dress_popup(
    commands: &mut Commands,
    popup: Entity,
    items: &[MenuItemSpec],
    style: &MenuStyle,
) {
    // `Popover` positions the popup (and sets it absolute); this is size and
    // chrome only. Bevy's `MenuPopup` is a modal tab group, so focus stays in
    // the subtree, and the popup keeps its surface for a theme change.
    commands.entity(popup).insert((
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(style.menu.width),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(SURFACE_PADDING)),
            border: UiRect::all(Val::Px(style.menu.border_width)),
            border_radius: BorderRadius::all(Val::Px(style.menu.corner_radius)),
            ..default()
        },
        MenuPopoverSurface,
        BackgroundColor(style.palette.popover),
        BorderColor::all(style.palette.border),
    ));

    let mut tab_index = 0i32;
    for (idx, item) in items.iter().enumerate() {
        if item.separator_before && idx > 0 {
            spawn_separator(commands, popup, style);
        }
        spawn_item(commands, popup, item, tab_index, style);
        if item.enabled {
            tab_index += 1;
        }
    }
}

/// The foreground a row's label resolves to.
///
/// Shared by the spawn and the repaint so the two cannot disagree.
/// Splitting it was the first thing this change did: the branch existed
/// only inside `spawn_item`, so a repaint would have had to restate it,
/// and a restated rule drifts.
fn label_color(palette: &crate::theme::ColorPalette, enabled: bool, destructive: bool) -> Color {
    if !enabled {
        palette.muted_foreground
    } else if destructive {
        palette.destructive
    } else {
        palette.popover_foreground
    }
}

/// Repaint an open menu when the theme changes underneath it.
///
/// # Why this is needed at all
///
/// A context menu is modal and dismisses on focus loss, which looks like
/// the tooltip's exemption — a popup that cannot outlive a palette swap
/// needs no repaint. It is not the same: dismissal is driven by *focus*,
/// and a theme change does not touch focus. A menu left open while
/// anything else recolours the app (a system dark/light follow, a
/// keybind, an extension) keeps every colour it was born with, and its
/// labels invert to unreadable against the new popover.
///
/// The hover fill is not here because it is not spawn state — it lives
/// in `MenuTokens` and is written by `paint_item_highlight` every frame
/// from a resource that already follows the palette.
pub(crate) fn repaint_menu_surfaces(
    palette: Res<crate::theme::ColorPalette>,
    menu: Res<crate::menu_tokens::MenuTokens>,
    mut surfaces: Query<(&mut BackgroundColor, &mut BorderColor), With<MenuPopoverSurface>>,
    mut separators: Query<&mut BackgroundColor, (With<MenuSeparator>, Without<MenuPopoverSurface>)>,
    rows: Query<(Option<&DestructiveRow>, Has<InteractionDisabled>, &Children)>,
    mut labels: Query<&mut TextColor, With<MenuItemLabel>>,
    mut muted: Query<&mut TextColor, (With<MenuItemMutedText>, Without<MenuItemLabel>)>,
) {
    let border_want = BorderColor::all(palette.border);
    for (mut bg, mut border) in &mut surfaces {
        if bg.0 != palette.popover {
            bg.0 = palette.popover;
        }
        if *border != border_want {
            *border = border_want;
        }
    }

    for mut bg in &mut separators {
        if bg.0 != menu.separator {
            bg.0 = menu.separator;
        }
    }

    // Resolved per row rather than per label, because the colour is a
    // property of the *row* (enabled, destructive) and the label is only
    // where it lands.
    for (destructive, disabled, children) in &rows {
        let want = label_color(&palette, !disabled, destructive.is_some());
        for child in children.iter() {
            if let Ok(mut color) = labels.get_mut(child)
                && color.0 != want
            {
                color.0 = want;
            }
        }
    }

    for mut color in &mut muted {
        if color.0 != palette.muted_foreground {
            color.0 = palette.muted_foreground;
        }
    }
}

fn spawn_separator(commands: &mut Commands, parent: Entity, style: &MenuStyle) {
    commands.spawn((
        MenuSeparator,
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(1.0),
            margin: UiRect::vertical(Val::Px(4.0)),
            ..default()
        },
        BackgroundColor(style.menu.separator),
        ChildOf(parent),
    ));
}

pub(crate) fn spawn_item(
    commands: &mut Commands,
    parent: Entity,
    spec: &MenuItemSpec,
    tab_index: i32,
    style: &MenuStyle,
) -> Entity {
    let fg = label_color(&style.palette, spec.enabled, spec.destructive);

    let row_node = Node {
        width: Val::Percent(100.0),
        height: Val::Px(style.menu.item_height),
        padding: UiRect::horizontal(Val::Px(style.menu.item_padding_x)),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        border_radius: BorderRadius::all(Val::Px(4.0)),
        ..default()
    };

    let has_children = spec.has_children();

    let mut row_cmds = commands.spawn((row_node, BackgroundColor(Color::NONE), ChildOf(parent)));
    // Behaviour, from `bevy_tempera_widgets`: identity, hover, focus, activation,
    // the submenu and its accessibility. A submenu row does not close the menu
    // on click; a leaf does.
    insert_item_behavior(&mut row_cmds, spec, tab_index);

    // The remaining half of what `label_color` needs. `enabled` is
    // already recoverable from `InteractionDisabled`; without this the
    // repaint would have to guess, and would silently turn every
    // destructive row into an ordinary one on the first theme change.
    if spec.destructive {
        row_cmds.insert(DestructiveRow);
    }

    let row = row_cmds.id();

    commands.spawn((
        MenuItemLabel,
        Text::new(spec.label.clone()),
        style.body_font(),
        TextColor(fg),
        Pickable::IGNORE,
        ChildOf(row),
    ));

    if has_children {
        commands.spawn((
            MenuItemMutedText,
            Text::new("›"),
            style.body_font(),
            TextColor(style.palette.muted_foreground),
            Pickable::IGNORE,
            ChildOf(row),
        ));
    } else if let Some(chord) = &spec.shortcut {
        crate::kbd::spawn_chord_inline(
            commands,
            row,
            &crate::kbd::KbdChord(chord.clone()),
            &style.font,
            &style.typography,
            style.palette.muted_foreground,
        );
    }

    row
}

// ---------------------------------------------------------------------------
// Hover & focus → highlight
// ---------------------------------------------------------------------------

/// Repaint row backgrounds based on hover + keyboard-focus state. One
/// system writes `BackgroundColor` so hover and arrow-key focus can't
/// fight over it.
pub fn paint_item_highlight(
    focus: Res<bevy::input_focus::InputFocus>,
    mut items: Query<
        (
            Entity,
            &bevy::picking::hover::Hovered,
            Has<bevy::ui::Pressed>,
            &mut BackgroundColor,
        ),
        With<TemperaMenuItem>,
    >,
    menu: Res<crate::menu_tokens::MenuTokens>,
) {
    let focused = focus.get();
    for (entity, hovered, pressed, mut bg) in &mut items {
        let active = hovered.get() || pressed || focused == Some(entity);
        let color = if active {
            menu.item_hover_bg
        } else {
            Color::NONE
        };
        if bg.0 != color {
            *bg = BackgroundColor(color);
        }
    }
}
