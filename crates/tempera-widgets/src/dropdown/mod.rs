//! Dropdown behaviour: a button that opens a popup menu of actions.
//!
//! Built the way `bevy_feathers` builds a menu, on Bevy's own parts:
//!
//! - [`DropdownButton`] is a Bevy `MenuButton` (click, Enter, Space and the
//!   arrow keys open it) with `has_popup = Menu` and `expanded` for assistive
//!   technology. It is a child of the [`Dropdown`] root, not the parent of the
//!   popup: a press inside a popup that is a child of a Bevy `Button` would
//!   activate the button.
//! - The popup is a Bevy `MenuPopup` ([`DropdownPopup`]), spawned on open and
//!   despawned on close. It is a child of the [`Dropdown`] root, so `Popover`
//!   places it against the trigger (below it, flipping above at the render
//!   target's edge), `OverrideClip` keeps a clipping ancestor from cutting it
//!   off, and it opens on the trigger's own render target. Bevy supplies arrow
//!   key navigation, Enter/Space activation, Escape and focus-loss dismissal.
//! - Rows are the shared menu rows (`insert_item_behavior`): activating one
//!   sends [`MenuItemActivated`](crate::menu::MenuItemActivated), the same
//!   message a context menu sends.
//!
//! What this module adds: opening and closing (Bevy leaves that to the menu's
//! owner), dismissal by an outside press of any button, and accessibility.
//!
//! The popup is spawned empty: [`DropdownPopupOpened`] tells the styled layer
//! to build the rows and dress the popup. Nothing here has a colour or a size.

use accesskit::{HasPopup, Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::{NavAction, TabNavigation};
use bevy::input_focus::{AutoFocus, FocusCause, InputFocus};
use bevy::picking::events::PointerPress;
use bevy::prelude::*;
use bevy::ui::{FocusPolicy, OverrideClip};
use bevy::ui_widgets::popover::{Popover, PopoverAlign, PopoverPlacement, PopoverSide};
use bevy::ui_widgets::{MenuAction, MenuButton, MenuEvent, MenuFocusState, MenuPopup};

use crate::menu::{MENU_Z_INDEX, MenuItemSpec};

#[cfg(test)]
mod tests;

/// Gap between the trigger and its menu.
pub const DROPDOWN_POPUP_GAP: f32 = 4.0;

/// How close to the render target's edge the popup may go.
pub const DROPDOWN_WINDOW_MARGIN: f32 = 4.0;

/// The dropdown root: the trigger's box, and the popup's parent. The
/// [`DropdownButton`] and, while open, the [`DropdownPopup`] are its children.
#[derive(Component, Debug)]
pub struct Dropdown;

/// The items the dropdown opens with. On the [`Dropdown`] root.
#[derive(Component, Debug, Clone)]
pub struct DropdownItems(pub Vec<MenuItemSpec>);

/// The trigger: a Bevy `MenuButton`. A child of the [`Dropdown`].
#[derive(Component, Debug, Default)]
#[require(MenuButton, AccessibilityNode(trigger_node()))]
pub struct DropdownButton;

/// The popup of an open dropdown: a Bevy `MenuPopup`. A child of the
/// [`Dropdown`], present exactly while it is open.
#[derive(Component, Debug)]
pub struct DropdownPopup;

/// Fired on a dropdown's popup when it has been spawned, empty. The styled
/// layer builds the rows (calling `insert_item_behavior` on each) and dresses
/// the popup.
#[derive(EntityEvent, Clone, Debug)]
pub struct DropdownPopupOpened {
    #[event_target]
    pub popup: Entity,
    pub dropdown: Entity,
    pub items: Vec<MenuItemSpec>,
}

fn trigger_node() -> AccessNode {
    let mut node = AccessNode::new(Role::Button);
    node.set_has_popup(HasPopup::Menu);
    node.set_expanded(false);
    node
}

/// `Popover` placements for a dropdown's menu: below the trigger aligned to its
/// start, then its end, then the same above.
pub fn dropdown_placements() -> Vec<PopoverPlacement> {
    let at = |side, align| PopoverPlacement {
        side,
        align,
        gap: DROPDOWN_POPUP_GAP,
    };
    vec![
        at(PopoverSide::Bottom, PopoverAlign::Start),
        at(PopoverSide::Bottom, PopoverAlign::End),
        at(PopoverSide::Top, PopoverAlign::Start),
        at(PopoverSide::Top, PopoverAlign::End),
    ]
}

/// Registers dropdown behaviour. Takes nothing from the host but Bevy's
/// `UiWidgetsPlugins` (button, menu, popover) and input focus.
pub struct DropdownBehaviorPlugin;

impl Plugin for DropdownBehaviorPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_menu_event)
            .add_observer(dismiss_on_outside_press)
            .add_observer(sync_expanded_on_open)
            .add_observer(sync_expanded_on_close)
            .add_systems(Update, focus_requested_rows);
    }
}

/// On a popup opened from the keyboard: take the focus to its first or last
/// row once the rows are focusable (visibility propagates the frame after they
/// spawn), retrying a few frames. Holds the row to go to and the attempts left.
#[derive(Component, Debug, Clone, Copy)]
struct RowFocusRequest(NavAction, u8);

const FOCUS_ATTEMPTS: u8 = 4;

fn focus_requested_rows(
    mut popups: Query<(Entity, &mut RowFocusRequest)>,
    tab_navigation: TabNavigation,
    focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let Some(mut focus) = focus else { return };
    for (popup, mut request) in &mut popups {
        if let Ok(row) = tab_navigation.initialize(popup, request.0) {
            focus.set(row, FocusCause::Navigated);
            commands.entity(popup).remove::<RowFocusRequest>();
        } else if request.1 == 0 {
            commands.entity(popup).remove::<RowFocusRequest>();
        } else {
            request.1 -= 1;
        }
    }
}

/// The owner of a Bevy menu answers its `MenuEvent`s: the button's `Open` and
/// `Toggle`, and `CloseAll` and `FocusRoot` from the popup and its items, all
/// bubble up to the root.
///
/// `MenuEvent` bubbles, so `source` is the entity currently being visited.
fn on_menu_event(
    mut on: On<MenuEvent>,
    dropdowns: Query<&DropdownItems, With<Dropdown>>,
    children: Query<&Children>,
    popups: Query<(), With<DropdownPopup>>,
    buttons: Query<(), With<DropdownButton>>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let root = on.source;
    let Ok(items) = dropdowns.get(root) else {
        return;
    };
    let popup = children
        .get(root)
        .ok()
        .and_then(|c| c.iter().find(|c| popups.contains(*c)));
    match on.action {
        MenuAction::Open(nav) => {
            on.propagate(false);
            if popup.is_none() {
                let popup = open_popup(&mut commands, root, items);
                commands
                    .entity(popup)
                    .insert(RowFocusRequest(nav, FOCUS_ATTEMPTS));
            }
        }
        MenuAction::Toggle => {
            on.propagate(false);
            match popup {
                Some(popup) => commands.entity(popup).try_despawn(),
                None => {
                    open_popup(&mut commands, root, items);
                }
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
                .get(root)
                .ok()
                .and_then(|c| c.iter().find(|c| buttons.contains(*c)));
            if let Some(button) = button {
                on.propagate(false);
                focus.set(button, FocusCause::Navigated);
            }
        }
    }
}

fn open_popup(commands: &mut Commands, root: Entity, items: &DropdownItems) -> Entity {
    // `Open` with the focus on the popup itself from the first frame: Bevy's
    // focus-loss dismissal is live at once, and the popup's arrow keys move
    // focus to the first or last row.
    let popup = commands
        .spawn((
            DropdownPopup,
            MenuPopup::default(),
            MenuFocusState::Open,
            AutoFocus,
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            Popover {
                positions: dropdown_placements(),
                window_margin: DROPDOWN_WINDOW_MARGIN,
            },
            OverrideClip,
            GlobalZIndex(MENU_Z_INDEX),
            FocusPolicy::Block,
            Name::new("tempera::dropdown::popup"),
            ChildOf(root),
        ))
        .id();
    commands.trigger(DropdownPopupOpened {
        popup,
        dropdown: root,
        items: items.0.clone(),
    });
    popup
}

/// Close the popup when a pointer press of any button lands outside it. Bevy
/// closes it when the focus leaves, which a right-click does not cause. A press
/// on the trigger is left to the button, which toggles.
///
/// Picking events bubble; only the first hop (the original target) acts.
fn dismiss_on_outside_press(
    on: On<PointerPress>,
    popups: Query<Entity, With<DropdownPopup>>,
    parents: Query<&ChildOf>,
    buttons: Query<(), With<DropdownButton>>,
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
    for popup in &popups {
        commands.trigger(MenuEvent {
            source: popup,
            action: MenuAction::CloseAll,
        });
    }
}

fn set_expanded(
    popup: Entity,
    expanded: bool,
    parents: &Query<&ChildOf>,
    children: &Query<&Children>,
    nodes: &mut Query<&mut AccessibilityNode, With<DropdownButton>>,
) {
    let Ok(root) = parents.get(popup).map(ChildOf::parent) else {
        return;
    };
    for child in children.get(root).into_iter().flatten() {
        if let Ok(mut node) = nodes.get_mut(*child) {
            node.0.set_expanded(expanded);
        }
    }
}

fn sync_expanded_on_open(
    on: On<Add<DropdownPopup>>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut nodes: Query<&mut AccessibilityNode, With<DropdownButton>>,
) {
    set_expanded(on.entity, true, &parents, &children, &mut nodes);
}

fn sync_expanded_on_close(
    on: On<Remove<DropdownPopup>>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut nodes: Query<&mut AccessibilityNode, With<DropdownButton>>,
) {
    set_expanded(on.entity, false, &parents, &children, &mut nodes);
}
