use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui::Selected;
use bevy::ui_widgets::ActiveDescendant;
use bevy_tempera_widgets::select::{
    Select, SelectListBox, SelectOptions, SelectPopupOpened, SelectValue, insert_option_behavior,
};

use super::components::{SelectChevron, SelectDisplayText};
use crate::context_menu::{MenuItemLabel, MenuItemMutedText, MenuPopoverSurface};
use crate::menu_tokens::MenuStyle;

/// Padding between the popup's edge and its rows.
const SURFACE_PADDING: f32 = 4.0;

/// How many rows show before the list scrolls.
const MAX_VISIBLE_ROWS: f32 = 8.0;

/// React to a select's popup opening: give it a surface and spawn one row per
/// option. `bevy_tempera_widgets` spawned the popup (a `Popover` child of the
/// select, so it is placed against it) and the list box; this is size and
/// chrome only.
pub fn dress_popup(
    on: On<SelectPopupOpened>,
    mut nodes: Query<&mut Node>,
    mut commands: Commands,
    style: MenuStyle,
) {
    if let Ok(mut node) = nodes.get_mut(on.popup) {
        node.flex_direction = FlexDirection::Column;
        node.padding = UiRect::all(Val::Px(SURFACE_PADDING));
        node.border = UiRect::all(Val::Px(style.menu.border_width));
        node.border_radius = BorderRadius::all(Val::Px(style.menu.corner_radius));
    }
    if let Ok(mut node) = nodes.get_mut(on.list_box) {
        node.max_height = Val::Px(MAX_VISIBLE_ROWS * style.menu.item_height);
    }
    commands.entity(on.popup).insert((
        MenuPopoverSurface,
        BackgroundColor(style.palette.popover),
        BorderColor::all(style.palette.border),
    ));

    for option in &on.options {
        let selected = option.id == on.value;
        let mut row = commands.spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(style.menu.item_height),
                flex_shrink: 0.0,
                padding: UiRect::horizontal(Val::Px(style.menu.item_padding_x)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(Color::NONE),
            ChildOf(on.list_box),
        ));
        // Behaviour, from `bevy_tempera_widgets`: `ListItem`, the option id,
        // `Selected` on the current value, the accessibility node.
        insert_option_behavior(&mut row, option, selected);
        let row = row.id();

        commands.spawn((
            MenuItemLabel,
            Text::new(option.label.clone()),
            style.body_font(),
            TextColor(style.palette.popover_foreground),
            bevy::picking::Pickable::IGNORE,
            ChildOf(row),
        ));
        if selected {
            commands.spawn((
                MenuItemMutedText,
                Text::new("\u{2713}"),
                style.body_font(),
                TextColor(style.palette.muted_foreground),
                bevy::picking::Pickable::IGNORE,
                ChildOf(row),
            ));
        }
    }
}

/// Row backgrounds: the active row (hovered, or the list box's active
/// descendant while it holds the focus) takes the hover fill; the selected row
/// the stronger one. One system writes `BackgroundColor`, so hover and arrow-key
/// navigation cannot fight over it.
pub(crate) fn paint_option_highlight(
    menu: Res<crate::menu_tokens::MenuTokens>,
    focus: Res<InputFocus>,
    list_boxes: Query<&ActiveDescendant, With<SelectListBox>>,
    mut rows: Query<
        (
            Entity,
            &ChildOf,
            &bevy::picking::hover::Hovered,
            Has<Selected>,
            &mut BackgroundColor,
        ),
        With<bevy_tempera_widgets::select::OptionId>,
    >,
) {
    for (row, parent, hovered, selected, mut bg) in &mut rows {
        let keyboard_active = list_boxes
            .get(parent.parent())
            .is_ok_and(|active| active.0 == Some(row) && focus.get() == Some(parent.parent()));
        let color = if hovered.get() || keyboard_active {
            menu.item_hover_bg
        } else if selected {
            menu.item_active_bg
        } else {
            Color::NONE
        };
        if bg.0 != color {
            bg.0 = color;
        }
    }
}

/// Keep the display text showing the label of the current [`SelectValue`],
/// however the value came to change.
pub(crate) fn sync_display_text(
    selects: Query<(Entity, &SelectValue, &SelectOptions), (With<Select>, Changed<SelectValue>)>,
    children: Query<&Children>,
    mut texts: Query<&mut Text, With<SelectDisplayText>>,
) {
    for (select, value, options) in &selects {
        let label = options
            .0
            .iter()
            .find(|o| o.id == value.0)
            .map(|o| o.label.as_str())
            .unwrap_or_default();
        for child in children.iter_descendants(select) {
            if let Ok(mut text) = texts.get_mut(child)
                && **text != label
            {
                **text = label.to_string();
            }
        }
    }
}

/// Hover bg tint on the select trigger.
///
/// Reads [`MenuTokens`] rather than the two hardcoded white alphas it used
/// to hold: those were a copy *by value* of `item_hover_bg` and
/// `item_active_bg`, so a recoloured theme could never have reached this
/// widget even once the gating was fixed. The select's trigger is a menu
/// surface, so it takes the menu's colours.
pub(crate) fn paint_select_hover(
    menu: Res<crate::menu_tokens::MenuTokens>,
    palette: Res<crate::theme::ColorPalette>,
    mut selects: Query<
        (
            &bevy::picking::hover::Hovered,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        With<Select>,
    >,
    mut display: Query<&mut TextColor, (With<SelectDisplayText>, Without<SelectChevron>)>,
    mut chevrons: Query<&mut TextColor, With<SelectChevron>>,
) {
    // The border and the two text nodes are painted once at spawn, so before
    // this they kept the old theme's colours while the fill above followed
    // `MenuTokens`. The display text takes `foreground`, which *inverts*
    // between palettes — in a light theme it went white-on-white and the
    // select looked empty rather than unthemed.
    let border_want = BorderColor::all(palette.border);
    for mut color in &mut display {
        if color.0 != palette.foreground {
            color.0 = palette.foreground;
        }
    }
    for mut color in &mut chevrons {
        if color.0 != palette.muted_foreground {
            color.0 = palette.muted_foreground;
        }
    }

    let resting = menu.item_hover_bg;
    let hovered_bg = menu.item_active_bg;
    for (hovered, mut bg, mut border) in &mut selects {
        let target = if hovered.get() { hovered_bg } else { resting };
        if bg.0 != target {
            bg.0 = target;
        }
        if *border != border_want {
            *border = border_want;
        }
    }
}
