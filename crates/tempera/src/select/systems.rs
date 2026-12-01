use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, ComputedUiTargetCamera, UiGlobalTransform};

use super::components::{Select, SelectChevron, SelectDisplayText, SelectOptions, SelectValue};
use crate::context_menu::{MenuItemActivated, MenuItemSpec, MenuRequest, OpenContextMenu};
use bevy::ui_widgets::ValueChange;

/// On click of a Select trigger, build MenuItemSpecs from its
/// options and open a context menu popup anchored below the trigger.
pub(crate) fn open_on_click(
    on: On<PointerClick>,
    selects: Query<
        (
            Entity,
            &SelectOptions,
            &SelectValue,
            &ComputedNode,
            &UiGlobalTransform,
            Option<&ComputedUiTargetCamera>,
        ),
        With<Select>,
    >,
    mut writer: MessageWriter<OpenContextMenu>,
) {
    let Ok((entity, options, current, node, transform, camera)) = selects.get(on.entity) else {
        return;
    };

    let scale = node.inverse_scale_factor();
    let center = transform.translation * scale;
    let half = node.size() * scale * 0.5;
    let anchor = Vec2::new(center.x - half.x, center.y + half.y + 2.0);

    let items: Vec<MenuItemSpec> = options
        .0
        .iter()
        .map(|opt| {
            let mut spec = MenuItemSpec::new(&opt.id).label(if opt.id == current.0 {
                format!("✓ {}", opt.label)
            } else {
                format!("   {}", opt.label)
            });
            spec = spec.origin(entity);
            spec
        })
        .collect();

    let mut request = MenuRequest::new(anchor, items);
    // Open on the render target the select is on.
    request.camera = camera.and_then(ComputedUiTargetCamera::get);
    writer.write(OpenContextMenu(request));
}

/// When a menu item is activated and its origin points to a Select entity,
/// propose the pick as a final `ValueChange<String>` carrying the option id.
/// Does not write [`SelectValue`]; picking the current value proposes nothing.
pub(crate) fn on_menu_item_activated(
    mut events: MessageReader<MenuItemActivated>,
    selects: Query<&SelectValue, With<Select>>,
    mut commands: Commands,
) {
    for ev in events.read() {
        let Some(origin) = ev.entity else {
            continue;
        };
        let Ok(value) = selects.get(origin) else {
            continue;
        };
        if value.0 == ev.id {
            continue;
        }
        commands.trigger(ValueChange {
            source: origin,
            value: ev.id.clone(),
            is_final: true,
        });
    }
}

/// Opt-in observer: apply a `ValueChange<String>` proposed by a select to its
/// [`SelectValue`]. The display text follows the value on its own.
///
/// Not registered by tempera. Add it with `app.add_observer(select_self_update)`
/// or through [`crate::TemperaSelfUpdatePlugin`]. Ids that are not one of the
/// select's options are ignored.
pub fn select_self_update(
    on: On<ValueChange<String>>,
    mut selects: Query<(&mut SelectValue, &SelectOptions), With<Select>>,
) {
    let Ok((mut value, options)) = selects.get_mut(on.source) else {
        return;
    };
    if value.0 != on.value && options.0.iter().any(|o| o.id == on.value) {
        value.0 = on.value.clone();
    }
}

/// Keep the display text showing the label of the current [`SelectValue`],
/// however the value came to change.
pub(crate) fn sync_display_text(
    selects: Query<(&SelectValue, &SelectOptions, &Children), (With<Select>, Changed<SelectValue>)>,
    mut texts: Query<&mut Text, With<SelectDisplayText>>,
) {
    for (value, options, children) in &selects {
        let label = options
            .0
            .iter()
            .find(|o| o.id == value.0)
            .map(|o| o.label.as_str())
            .unwrap_or_default();
        for child in children.iter() {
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
