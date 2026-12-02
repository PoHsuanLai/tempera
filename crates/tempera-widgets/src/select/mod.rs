//! Select behaviour: a button that opens a popup list of options and proposes
//! the one picked.
//!
//! Built the way `bevy_feathers` builds its select, on Bevy's own parts:
//!
//! - [`SelectButton`] is a Bevy `MenuButton` (click, Enter, Space and the arrow
//!   keys open it) and carries `Role::ComboBox`, `has_popup = ListBox` and
//!   `expanded`.
//! - The popup is a Bevy `MenuPopup` ([`SelectPopup`]), spawned on open and
//!   despawned on close. It is a child of the [`Select`] root, so `Popover`
//!   places it against the select (below, flipping above at the render
//!   target's edge) and `OverrideClip` keeps a clipping ancestor from cutting
//!   it off. Bevy closes it when the focus leaves.
//! - The options are a Bevy `ListBox` ([`SelectListBox`]) of `ListItem`s, one per
//!   option, each carrying an [`OptionId`]. The current value is Bevy's
//!   `Selected` on its row, and the list box's `ActiveDescendant` starts on it,
//!   so the popup opens with the current value highlighted. Arrow keys, Home,
//!   End, Enter and Space are the list box's; Escape is this module's.
//!
//! What this module adds: opening and closing (Bevy leaves that to the menu's
//! owner), turning the list box's `ValueChange<Entity>` into
//! `ValueChange<String>` on the select (the option id), `Escape`, dismissal by
//! an outside press of any button, and the accessibility nodes.
//!
//! Like every widget here, a select **proposes**: a pick fires
//! `ValueChange<String>` on the [`Select`] and leaves [`SelectValue`] alone.
//! The app writes it, or adds the opt-in [`select_self_update`].
//!
//! The popup is spawned empty: [`SelectPopupOpened`] tells the styled layer to
//! build the rows (calling [`insert_option_behavior`] on each) and dress the
//! popup. Nothing here has a colour or a size.
//!
//! ## Not in Bevy yet
//!
//! `ListBox` has no type-ahead (typing to jump to an option) and no disabled
//! option in [`SelectOption`]; neither is faked here.

use accesskit::{HasPopup, Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{AutoFocus, FocusCause, FocusedInput, InputFocus};
use bevy::picking::events::PointerPress;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, FocusPolicy, OverrideClip, Selected};
use bevy::ui_widgets::popover::{Popover, PopoverAlign, PopoverPlacement, PopoverSide};
use bevy::ui_widgets::{
    ListBox, ListItem, MenuAction, MenuButton, MenuEvent, MenuFocusState, MenuPopup,
    ReselectListRow, ScrollArea, ValueChange,
};

#[cfg(test)]
mod tests;

/// Z-order of a select's popup: with the context menu, above tooltips and
/// below modals.
pub const SELECT_Z_INDEX: i32 = crate::menu::MENU_Z_INDEX;

/// How close to the render target's edge the popup may go.
pub const SELECT_WINDOW_MARGIN: f32 = 4.0;

/// Gap between the select and its popup.
pub const SELECT_POPUP_GAP: f32 = 2.0;

/// The select root. The [`SelectButton`] and, while open, the [`SelectPopup`]
/// are its children.
#[derive(Component, Debug)]
pub struct Select;

/// The current value: the id of the selected option. Written by the app, in
/// response to the select's `ValueChange<String>` (or by the opt-in
/// [`select_self_update`]).
#[derive(Component, Debug, Clone)]
pub struct SelectValue(pub String);

/// The available options.
#[derive(Component, Debug, Clone)]
pub struct SelectOptions(pub Vec<SelectOption>);

/// One option: the id the select proposes, and the text it shows.
#[derive(Debug, Clone)]
pub struct SelectOption {
    pub id: String,
    pub label: String,
}

/// The select's trigger: a Bevy `MenuButton` that is also the combobox for
/// assistive technology. A child of the [`Select`].
#[derive(Component, Debug, Default)]
#[require(MenuButton, TabIndex(0), Hovered, AccessibilityNode(combobox_node()))]
pub struct SelectButton;

/// The popup of an open select: a Bevy `MenuPopup`. A child of the [`Select`],
/// present exactly while it is open.
#[derive(Component, Debug)]
pub struct SelectPopup;

/// The `ListBox` inside the popup, the parent of the option rows.
#[derive(Component, Debug)]
pub struct SelectListBox;

/// On an option row (a Bevy `ListItem`): the id of the option it stands for.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct OptionId(pub String);

/// Fired on a select's popup when it has been spawned, empty. The styled layer
/// builds the rows in `list_box` (calling [`insert_option_behavior`] on each)
/// and dresses the popup.
#[derive(EntityEvent, Clone, Debug)]
pub struct SelectPopupOpened {
    #[event_target]
    pub popup: Entity,
    pub select: Entity,
    pub list_box: Entity,
    pub options: Vec<SelectOption>,
    /// The id of the current value; its row is the one to mark `Selected`.
    pub value: String,
    /// The select's width in logical pixels, for a popup at least as wide.
    pub width: f32,
}

fn combobox_node() -> AccessNode {
    let mut node = AccessNode::new(Role::ComboBox);
    node.set_has_popup(HasPopup::Listbox);
    node.set_expanded(false);
    node
}

/// `Popover` placements for a select's popup: below the select aligned to its
/// start, then its end, then the same above.
pub fn select_placements() -> Vec<PopoverPlacement> {
    let at = |side, align| PopoverPlacement {
        side,
        align,
        gap: SELECT_POPUP_GAP,
    };
    vec![
        at(PopoverSide::Bottom, PopoverAlign::Start),
        at(PopoverSide::Bottom, PopoverAlign::End),
        at(PopoverSide::Top, PopoverAlign::Start),
        at(PopoverSide::Top, PopoverAlign::End),
    ]
}

/// Add the behaviour components for one option row. The styled layer calls
/// this on the row entity it spawns, then adds the label and the colours.
///
/// The row is a `ListItem` with the option's id, and `Selected` when it is the
/// current value. For assistive technology it is `Role::ListBoxOption` named by
/// the label.
pub fn insert_option_behavior(row: &mut EntityCommands, option: &SelectOption, selected: bool) {
    let mut node = AccessNode::new(Role::ListBoxOption);
    node.set_label(option.label.as_str());
    node.set_selected(selected);
    row.insert((
        ListItem,
        OptionId(option.id.clone()),
        Hovered::default(),
        AccessibilityNode(node),
    ));
    if selected {
        row.insert(Selected);
    }
}

/// Registers select behaviour. Takes nothing from the host but Bevy's
/// `UiWidgetsPlugins` (menu, list box, popover) and input focus.
pub struct SelectBehaviorPlugin;

impl Plugin for SelectBehaviorPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_menu_event)
            .add_observer(on_pick)
            .add_observer(on_reselect)
            .add_observer(close_on_escape)
            .add_observer(dismiss_on_outside_press)
            .add_observer(sync_expanded_on_open)
            .add_observer(sync_expanded_on_close)
            .add_systems(Update, sync_value_node);
    }
}

// ---------------------------------------------------------------------------
// Open, toggle, close
// ---------------------------------------------------------------------------

/// The owner of a Bevy menu answers its `MenuEvent`s. For a select that is the
/// root: the button's `Open`/`Toggle` bubble up to it, as do `CloseAll` and
/// `FocusRoot` from the popup.
///
/// `MenuEvent` bubbles, so `source` is the entity currently being visited.
fn on_menu_event(
    mut on: On<MenuEvent>,
    selects: Query<(&SelectOptions, &SelectValue, &ComputedNode), With<Select>>,
    children: Query<&Children>,
    popups: Query<(), With<SelectPopup>>,
    buttons: Query<(), With<SelectButton>>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let select = on.source;
    let Ok((options, value, computed)) = selects.get(select) else {
        return;
    };
    let popup = children
        .get(select)
        .ok()
        .and_then(|c| c.iter().find(|c| popups.contains(*c)));
    let open = |commands: &mut Commands| {
        open_popup(commands, select, options, value, computed);
    };

    match on.action {
        MenuAction::Open(_) => {
            on.propagate(false);
            if popup.is_none() {
                open(&mut commands);
            }
        }
        MenuAction::Toggle => {
            on.propagate(false);
            match popup {
                Some(popup) => commands.entity(popup).try_despawn(),
                None => open(&mut commands),
            }
        }
        MenuAction::CloseAll => {
            on.propagate(false);
            if let Some(popup) = popup {
                commands.entity(popup).try_despawn();
            }
        }
        MenuAction::FocusRoot => {
            let button = children
                .get(select)
                .ok()
                .and_then(|c| c.iter().find(|c| buttons.contains(*c)));
            if let Some(button) = button {
                on.propagate(false);
                focus.set(button, FocusCause::Navigated);
            }
        }
    }
}

fn open_popup(
    commands: &mut Commands,
    select: Entity,
    options: &SelectOptions,
    value: &SelectValue,
    computed: &ComputedNode,
) {
    let width = computed.size().x * computed.inverse_scale_factor();
    // `Open` with the focus on the list box from the first frame (`AutoFocus`):
    // Bevy's focus-loss dismissal is live at once, and does not depend on
    // visibility having propagated to the rows, as its own `Opening` focus
    // pass does. The list box starts on the selected row (`ActiveDescendant`),
    // so `nav`, which Bevy uses to pick the first or last item, does not apply.
    let popup = commands
        .spawn((
            SelectPopup,
            MenuPopup::default(),
            MenuFocusState::Open,
            Node {
                position_type: PositionType::Absolute,
                min_width: Val::Px(width),
                ..default()
            },
            Popover {
                positions: select_placements(),
                window_margin: SELECT_WINDOW_MARGIN,
            },
            OverrideClip,
            GlobalZIndex(SELECT_Z_INDEX),
            FocusPolicy::Block,
            Name::new("tempera::select::popup"),
            ChildOf(select),
        ))
        .id();
    let list_box = commands
        .spawn((
            SelectListBox,
            ListBox,
            AutoFocus,
            TabIndex(0),
            ScrollArea,
            Node {
                flex_direction: FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                ..default()
            },
            Name::new("tempera::select::list"),
            ChildOf(popup),
        ))
        .id();
    commands.trigger(SelectPopupOpened {
        popup,
        select,
        list_box,
        options: options.0.clone(),
        value: value.0.clone(),
        width,
    });
}

/// The popup, and the select it belongs to, that contain `entity`.
fn popup_of(
    entity: Entity,
    parents: &Query<&ChildOf>,
    popups: &Query<&ChildOf, With<SelectPopup>>,
) -> Option<(Entity, Entity)> {
    std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .find_map(|e| popups.get(e).ok().map(|child_of| (e, child_of.parent())))
}

/// Close the popup, handing the focus back to the button first so that Bevy
/// does not read the empty focus as a second dismissal.
fn close(commands: &mut Commands, popup: Entity) {
    commands.trigger(MenuEvent {
        source: popup,
        action: MenuAction::FocusRoot,
    });
    commands.trigger(MenuEvent {
        source: popup,
        action: MenuAction::CloseAll,
    });
}

// ---------------------------------------------------------------------------
// Picking
// ---------------------------------------------------------------------------

/// The list box proposes a row; the select proposes its option id and closes.
fn on_pick(
    on: On<ValueChange<Entity>>,
    list_boxes: Query<(), With<SelectListBox>>,
    options: Query<&OptionId>,
    parents: Query<&ChildOf>,
    popups: Query<&ChildOf, With<SelectPopup>>,
    mut commands: Commands,
) {
    if !list_boxes.contains(on.source) {
        return;
    }
    let (Ok(option), Some((popup, select))) = (
        options.get(on.value),
        popup_of(on.source, &parents, &popups),
    ) else {
        return;
    };
    commands.trigger(ValueChange {
        source: select,
        value: option.0.clone(),
        is_final: true,
    });
    close(&mut commands, popup);
}

/// Committing the option that is already selected changes nothing, and closes.
fn on_reselect(
    on: On<ReselectListRow>,
    list_boxes: Query<(), With<SelectListBox>>,
    parents: Query<&ChildOf>,
    popups: Query<&ChildOf, With<SelectPopup>>,
    mut commands: Commands,
) {
    if !list_boxes.contains(on.source) {
        return;
    }
    if let Some((popup, _)) = popup_of(on.source, &parents, &popups) {
        close(&mut commands, popup);
    }
}

/// Bevy's menu handles Escape only when the popup itself holds the focus; here
/// the list box does.
fn close_on_escape(
    mut on: On<FocusedInput<KeyboardInput>>,
    list_boxes: Query<(), With<SelectListBox>>,
    parents: Query<&ChildOf>,
    popups: Query<&ChildOf, With<SelectPopup>>,
    mut commands: Commands,
) {
    let input = &on.input;
    if input.key_code != KeyCode::Escape
        || input.state != ButtonState::Pressed
        || !list_boxes.contains(on.focused_entity)
    {
        return;
    }
    if let Some((popup, _)) = popup_of(on.focused_entity, &parents, &popups) {
        on.propagate(false);
        close(&mut commands, popup);
    }
}

/// Close the popup when a pointer press of any button lands outside it. Bevy
/// closes it when the focus leaves, which a right-click does not cause. A press
/// on the select's own button is left to the button, which toggles.
///
/// Picking events bubble; only the first hop (the original target) acts.
fn dismiss_on_outside_press(
    on: On<PointerPress>,
    popups: Query<(Entity, &ChildOf), With<SelectPopup>>,
    parents: Query<&ChildOf>,
    buttons: Query<(), With<SelectButton>>,
    mut commands: Commands,
) {
    if on.event_target() != on.original_event_target() || popups.is_empty() {
        return;
    }
    let target = on.original_event_target();
    let mut chain = std::iter::once(target).chain(parents.iter_ancestors(target));
    if chain.any(|e| buttons.contains(e) || popups.contains(e)) {
        return;
    }
    for (popup, _) in &popups {
        close(&mut commands, popup);
    }
}

// ---------------------------------------------------------------------------
// Accessibility
// ---------------------------------------------------------------------------

fn set_expanded(
    popup: Entity,
    expanded: bool,
    parents: &Query<&ChildOf>,
    children: &Query<&Children>,
    nodes: &mut Query<&mut AccessibilityNode, With<SelectButton>>,
) {
    let Ok(select) = parents.get(popup).map(ChildOf::parent) else {
        return;
    };
    for child in children.iter_descendants(select) {
        if let Ok(mut node) = nodes.get_mut(child) {
            node.0.set_expanded(expanded);
        }
    }
}

fn sync_expanded_on_open(
    on: On<Add<SelectPopup>>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut nodes: Query<&mut AccessibilityNode, With<SelectButton>>,
) {
    set_expanded(on.entity, true, &parents, &children, &mut nodes);
}

fn sync_expanded_on_close(
    on: On<Remove<SelectPopup>>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut nodes: Query<&mut AccessibilityNode, With<SelectButton>>,
) {
    set_expanded(on.entity, false, &parents, &children, &mut nodes);
}

/// The combobox's accessible value is the label of the current option.
fn sync_value_node(
    selects: Query<
        (&SelectValue, &SelectOptions, &Children),
        (
            With<Select>,
            Or<(Changed<SelectValue>, Changed<SelectOptions>)>,
        ),
    >,
    mut nodes: Query<&mut AccessibilityNode, With<SelectButton>>,
) {
    for (value, options, children) in &selects {
        let label = options
            .0
            .iter()
            .find(|o| o.id == value.0)
            .map(|o| o.label.as_str())
            .unwrap_or_default();
        for child in children.iter() {
            if let Ok(mut node) = nodes.get_mut(child) {
                node.0.set_value(label);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Opt-in self update
// ---------------------------------------------------------------------------

/// Opt-in observer: apply a `ValueChange<String>` proposed by a select to its
/// [`SelectValue`].
///
/// Not registered by this crate. Add it with `app.add_observer(select_self_update)`
/// or through `tempera::TemperaSelfUpdatePlugin`. Ids that are not one of the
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
