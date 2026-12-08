//! Menu behaviour: open at a point, placement, dismissal, submenus,
//! accessibility.
//!
//! Bevy's `bevy_ui_widgets::menu` supplies the popup, the items, keyboard
//! navigation, activation and focus-loss dismissal. This module adds what it
//! lacks:
//!
//! - **Open at a point.** An [`OpenContextMenu`] message spawns a zero-size,
//!   absolutely positioned [`MenuAnchor`] as a UI root of the request's render
//!   target (`UiTargetCamera`, no `PrimaryWindow`), and the root `MenuPopup`
//!   as its child with a `Popover` list: below-start, below-end, above-start,
//!   above-end. The cursor is the anchor, so the menu opens right and down,
//!   and flips left and up at the window edges.
//! - **Outside presses.** One picking observer sends `MenuAction::CloseAll`
//!   when a pointer press lands outside the open menu tree. Bevy dismisses on
//!   focus loss, which a right-click does not cause; this covers every button.
//! - **Submenus.** Bevy has none (see the TODO in `menu_on_lose_focus`). A row
//!   with [`HasSubMenu`] opens a popup after [`SubmenuTimings::open`] of hover
//!   and closes it [`SubmenuTimings::close`] after the pointer leaves the row
//!   *and* the popup. The popup is a `Popover` child of its row, right of it
//!   and falling back to the left, so `Hovered` on the row already covers the
//!   pointer being inside the submenu.
//! - **Accessibility.** Popups carry Bevy's `Role::MenuListPopup`; a row with a
//!   submenu is a `MenuItem` with `has_popup = Menu` and `expanded` following
//!   whether the submenu is open.
//!
//! This crate spawns *empty* popups and fires [`MenuLevelOpened`] with the
//! items for the level. The styled layer reacts by spawning rows (calling
//! [`insert_item_behavior`] on each) and dressing the popup; nothing here has a
//! colour or a size.
//!
//! ## Submenus and Bevy's focus-loss dismissal
//!
//! Bevy closes a `MenuPopup` in state `Opening`/`Open` when focus leaves its
//! subtree, and fires `CloseAll` from *that popup*, which closes the root.
//! Two things keep submenus out of that:
//!
//! 1. A submenu popup is a descendant of its row, which is a descendant of the
//!    root popup, so focus inside a submenu is still inside the root's subtree
//!    and the root stays open.
//! 2. A submenu's `MenuFocusState` stays `Closed`, so Bevy never manages its
//!    focus. Were it `Open`, moving focus back to the parent row (arrow left)
//!    would look like focus loss and close the whole tree. Keyboard focus into
//!    and out of a submenu is done here instead ([`MenuSystems::Submenus`]).
//!
//! Closing a submenu that holds the focus first moves the focus to its row;
//! otherwise the focus would dangle and Bevy would close the root.
//!
//! Escape inside a submenu closes the whole tree (Bevy's behaviour).

use std::time::Duration;

use accesskit::{HasPopup, Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::camera::visibility::VisibilitySystems;
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::tab_navigation::{NavAction, TabIndex, TabNavigation};
use bevy::input_focus::{AutoFocus, FocusCause, FocusedInput, InputFocus, InputFocusSystems};
use bevy::picking::Pickable;
use bevy::picking::events::PointerClick;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{FocusPolicy, InteractionDisabled, OverrideClip, UiTargetCamera};
use bevy::ui_widgets::popover::{Popover, PopoverAlign, PopoverPlacement, PopoverSide};
use bevy::ui_widgets::{Activate, MenuAction, MenuEvent, MenuFocusState, MenuItem, MenuPopup};

mod spec;
#[cfg(test)]
mod tests;

pub use spec::{MenuItemSpec, MenuRequest};

/// Z-order of the root menu popup: above tooltips, below modals. A submenu `n`
/// levels deep is `n` above it.
pub const MENU_Z_INDEX: i32 = 3000;

/// How close to the window edge a menu popup may go.
pub const MENU_WINDOW_MARGIN: f32 = 4.0;

/// Message: open a context menu at a point. Any open menu is despawned first.
#[derive(Message, Debug, Clone, Reflect)]
pub struct OpenContextMenu(pub MenuRequest);

/// Entity event: the user clicked or keyboard-activated an item. Targets the
/// item row.
///
/// Carries the string `id` supplied via [`MenuItemSpec::new`] and the
/// caller-side definition `origin` from [`MenuItemSpec::origin`] (when set).
/// Observe it globally (`On<MenuItemActivated>`) or on the row.
#[derive(EntityEvent, Debug, Clone, Reflect)]
#[reflect(Event)]
pub struct MenuItemActivated {
    /// The activated item row.
    #[event_target]
    pub item: Entity,
    /// The caller's id for the item, from [`MenuItemSpec::new`].
    pub id: String,
    /// The spec's `origin` entity, echoed back; `None` if it had none.
    pub origin: Option<Entity>,
}

/// Entity event: a context menu closed, for any reason (Escape, activation, a
/// press outside, focus loss, despawn). Targets the menu's root popup, which is
/// being removed.
#[derive(EntityEvent, Debug, Clone, Copy, Reflect)]
#[reflect(Event)]
pub struct MenuClosed {
    /// The root popup that closed.
    #[event_target]
    pub root: Entity,
}

/// The zero-size node at the point a context menu opened at. A UI root; the
/// root popup is its child and `Popover` places the popup against it.
/// Despawning it closes the whole menu.
#[derive(Component, Debug, Clone, Copy, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct MenuAnchor;

/// On a [`MenuAnchor`]: the entity that held the focus when the menu opened.
/// When the menu closes the focus goes back to it, so keys (an Escape meant for
/// a dialog underneath) reach where they did before. `None` if nothing had it.
#[derive(Component, Debug, Clone, Copy, Reflect)]
#[reflect(Component)]
pub struct MenuFocusReturn(pub Option<Entity>);

/// The root popup of an open context menu. Submenus do not carry it.
#[derive(Component, Debug, Clone, Copy, Reflect)]
#[reflect(Component)]
pub struct MenuRootMarker;

/// The identity of a menu row: the caller's string id and definition entity.
/// Sits next to Bevy's `MenuItem`, which drives focus, keyboard and click.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct TemperaMenuItem {
    /// The caller's id for the row.
    pub id: String,
    /// Mirrors [`MenuItemSpec::origin`], echoed back on activation.
    pub origin: Option<Entity>,
}

/// A row that has a submenu. Stores the child specs the popup is built from.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct HasSubMenu(pub Vec<MenuItemSpec>);

/// On a submenu popup: the row that owns it. A relationship, so the row's
/// [`OpenSubMenu`] is kept in step however the popup goes away.
#[derive(Component, Debug, Reflect)]
#[reflect(Component)]
#[component(immutable)]
#[relationship(relationship_target = OpenSubMenu)]
pub struct SubMenuOf(pub Entity);

/// On a row: its submenu popup, present exactly while the submenu is open.
#[derive(Component, Debug, Reflect)]
#[reflect(Component)]
#[relationship_target(relationship = SubMenuOf, linked_spawn)]
pub struct OpenSubMenu(Vec<Entity>);

impl OpenSubMenu {
    /// The popup entity.
    pub fn popup(&self) -> Option<Entity> {
        self.0.first().copied()
    }
}

/// Hover delays for a menu's submenus. Data on the root popup; replace it
/// there to retime a menu. Not a theme token.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct SubmenuTimings {
    /// Hover on a row before its submenu opens.
    pub open: Duration,
    /// Time after the pointer leaves a row and its submenu before the submenu
    /// closes. Long enough to cross the gap between the two.
    pub close: Duration,
}

impl Default for SubmenuTimings {
    fn default() -> Self {
        Self {
            open: Duration::from_millis(100),
            close: Duration::from_millis(150),
        }
    }
}

/// Fired on a popup when a menu level has been spawned, empty. The styled
/// layer builds the rows (calling [`insert_item_behavior`] on each) and dresses
/// the popup.
#[derive(EntityEvent, Clone, Debug, Reflect)]
#[reflect(Event)]
pub struct MenuLevelOpened {
    /// The popup that was spawned.
    #[event_target]
    pub popup: Entity,
    /// The items to build rows for.
    pub items: Vec<MenuItemSpec>,
    /// `0` for the root popup, `1` for its submenus, and so on.
    pub depth: u8,
    /// The row that owns this level, `None` for the root.
    pub parent_item: Option<Entity>,
}

/// Ordering for the menu systems.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuSystems {
    /// Spawns requested menus.
    Open,
    /// Hover timers, submenu open/close and keyboard focus into submenus.
    Submenus,
}

/// `Popover` placements for a context menu opened at a point: below-start,
/// below-end, above-start, above-end. Bevy takes the first that fits.
pub fn root_placements() -> Vec<PopoverPlacement> {
    let at = |side, align| PopoverPlacement {
        side,
        align,
        gap: 0.0,
    };
    vec![
        at(PopoverSide::Bottom, PopoverAlign::Start),
        at(PopoverSide::Bottom, PopoverAlign::End),
        at(PopoverSide::Top, PopoverAlign::Start),
        at(PopoverSide::Top, PopoverAlign::End),
    ]
}

/// `Popover` placements for a submenu: right of its row aligned to the row's
/// top, falling back to the left, then to bottom-aligned on either side.
pub fn submenu_placements() -> Vec<PopoverPlacement> {
    let at = |side, align| PopoverPlacement {
        side,
        align,
        gap: 0.0,
    };
    vec![
        at(PopoverSide::Right, PopoverAlign::Start),
        at(PopoverSide::Left, PopoverAlign::Start),
        at(PopoverSide::Right, PopoverAlign::End),
        at(PopoverSide::Left, PopoverAlign::End),
    ]
}

/// Add the behaviour components for one menu row. The styled layer calls this
/// on the row entity it spawns, then adds labels and colours.
///
/// A leaf row gets Bevy's `MenuItem` (click, Enter and Space activate and
/// close the tree). A row with children gets [`HasSubMenu`] instead, plus
/// `Role::MenuItem` with `has_popup = Menu`: clicking it must not close the
/// menu. Enabled rows are focusable (`TabIndex(tab_index)`); disabled ones
/// carry `InteractionDisabled`.
pub fn insert_item_behavior(row: &mut EntityCommands, spec: &MenuItemSpec, tab_index: i32) {
    row.insert((
        TemperaMenuItem {
            id: spec.id.clone(),
            origin: spec.origin,
        },
        Hovered::default(),
    ));
    if spec.has_children() {
        let mut node = AccessNode::new(Role::MenuItem);
        node.set_has_popup(HasPopup::Menu);
        node.set_expanded(false);
        row.insert((HasSubMenu(spec.children.clone()), AccessibilityNode(node)));
    } else {
        row.insert(MenuItem);
    }
    if spec.enabled {
        row.insert(TabIndex(tab_index));
    } else {
        row.insert(InteractionDisabled);
    }
}

/// Registers menu behaviour. Takes nothing from the host but Bevy's
/// `UiWidgetsPlugins` (menu and popover) and input focus.
pub struct MenuBehaviorPlugin;

impl Plugin for MenuBehaviorPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<OpenContextMenu>();
        app.register_type::<MenuItemActivated>();
        app.register_type::<MenuClosed>();
        app.register_type::<MenuAnchor>();
        app.register_type::<MenuRootMarker>();
        app.register_type::<MenuFocusReturn>();
        app.register_type::<TemperaMenuItem>();
        app.register_type::<HasSubMenu>();
        app.register_type::<SubMenuOf>();
        app.register_type::<OpenSubMenu>();
        app.register_type::<SubmenuTimings>();
        app.register_type::<MenuLevelOpened>();
        app.add_message::<OpenContextMenu>()
            .add_observer(on_activate)
            .add_observer(on_close_all)
            .add_observer(report_menu_closed)
            .add_observer(restore_focus_on_close)
            .add_observer(
                crate::popup::dismiss_on_outside_press::<MenuRootMarker, MenuAnchor, false>,
            )
            .add_observer(open_on_click)
            .add_observer(open_on_key)
            .add_observer(close_on_arrow_left)
            .add_observer(sync_expanded_on_open)
            .add_observer(sync_expanded_on_close)
            .configure_sets(Update, MenuSystems::Submenus.after(MenuSystems::Open))
            .add_systems(
                Update,
                (
                    open_requested_menus.in_set(MenuSystems::Open),
                    drive_submenus.in_set(MenuSystems::Submenus),
                ),
            )
            .add_systems(
                PostUpdate,
                focus_requested_submenus
                    .after(VisibilitySystems::VisibilityPropagate)
                    .before(InputFocusSystems::FocusChangeEvents),
            );
    }
}

// ---------------------------------------------------------------------------
// Open at a point
// ---------------------------------------------------------------------------

fn open_requested_menus(
    mut commands: Commands,
    mut requests: MessageReader<OpenContextMenu>,
    existing: Query<(Entity, &MenuFocusReturn), With<MenuAnchor>>,
    parents: Query<&ChildOf>,
    focus: Option<Res<InputFocus>>,
) {
    let Some(OpenContextMenu(request)) = requests.read().last().cloned() else {
        return;
    };
    // Focus to return to: the current one, unless it sits inside a menu this
    // request replaces, in which case that menu's own saved focus carries over.
    let focused = focus.as_deref().and_then(InputFocus::get);
    let mut previous = focused;
    for (anchor, saved) in &existing {
        if focused.is_some_and(|f| f == anchor || parents.iter_ancestors(f).any(|a| a == anchor)) {
            previous = saved.0;
        }
        commands.entity(anchor).try_despawn();
    }

    let mut anchor = commands.spawn((
        MenuAnchor,
        MenuFocusReturn(previous),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(request.anchor.x),
            top: Val::Px(request.anchor.y),
            width: Val::Px(0.0),
            height: Val::Px(0.0),
            ..default()
        },
        Pickable::IGNORE,
        Name::new("bevy_tempera::context_menu::anchor"),
    ));
    if let Some(camera) = request.camera {
        anchor.insert(UiTargetCamera(camera));
    }
    let anchor = anchor.id();

    // `MenuFocusState::Open` with focus on the popup itself: the popup holds
    // the focus until an item takes it, so Bevy's focus-loss dismissal is live
    // from the first frame.
    let popup = commands
        .spawn((
            MenuPopup::default(),
            MenuFocusState::Open,
            AutoFocus,
            MenuRootMarker,
            request.timings,
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            Popover {
                positions: root_placements(),
                window_margin: MENU_WINDOW_MARGIN,
            },
            OverrideClip,
            GlobalZIndex(MENU_Z_INDEX),
            FocusPolicy::Block,
            Name::new("bevy_tempera::context_menu"),
            ChildOf(anchor),
        ))
        .id();
    commands.trigger(MenuLevelOpened {
        popup,
        items: request.items,
        depth: 0,
        parent_item: None,
    });
}

// ---------------------------------------------------------------------------
// Activation, closing, dismissal
// ---------------------------------------------------------------------------

/// Bevy fires `Activate` for a clicked or keyboard-activated `MenuItem`;
/// report it by id so callers need not know entities.
fn on_activate(on: On<Activate>, items: Query<&TemperaMenuItem>, mut commands: Commands) {
    if let Ok(item) = items.get(on.entity) {
        commands.trigger(MenuItemActivated {
            item: on.entity,
            id: item.id.clone(),
            origin: item.origin,
        });
    }
}

/// Bevy sends `CloseAll` from an item or popup and expects the menu's owner to
/// act on it. A context menu has no `MenuButton` owner, so the root popup does:
/// it despawns the anchor, and the whole tree (submenus are descendants) goes.
///
/// `MenuEvent` bubbles, so `source` is the entity currently being visited.
fn on_close_all(
    mut on: On<MenuEvent>,
    roots: Query<&ChildOf, With<MenuRootMarker>>,
    anchors: Query<(), With<MenuAnchor>>,
    mut commands: Commands,
) {
    if !matches!(on.action, MenuAction::CloseAll) {
        return;
    }
    let Ok(parent) = roots.get(on.source) else {
        return;
    };
    let target = if anchors.contains(parent.parent()) {
        parent.parent()
    } else {
        on.source
    };
    commands.entity(target).try_despawn();
    on.propagate(false);
}

/// However a context menu closes (Escape, item pick, press outside, a new menu
/// replacing it), the focus must not stay on the popup that is going away: the
/// next key would be dispatched to the window instead of what was focused
/// before. Restore the focus recorded at open if that entity still exists;
/// otherwise clear it. A focus that already moved elsewhere (focus-loss
/// dismissal because the user clicked another widget) is left alone.
///
/// Runs on `Remove` so the hierarchy is still readable. Submenus never reach
/// it: they are not anchors, and closing one moves focus to its row.
fn restore_focus_on_close(
    on: On<Remove<MenuAnchor>>,
    saved: Query<&MenuFocusReturn>,
    parents: Query<&ChildOf>,
    entities: Query<Entity>,
    focus: Option<ResMut<InputFocus>>,
) {
    let Some(mut focus) = focus else { return };
    let anchor = on.entity;
    let Some(focused) = focus.get() else { return };
    let inside = focused == anchor
        || !entities.contains(focused)
        || parents.iter_ancestors(focused).any(|a| a == anchor);
    if !inside {
        return;
    }
    let target = saved
        .get(anchor)
        .ok()
        .and_then(|s| s.0)
        .filter(|e| *e != anchor && entities.contains(*e));
    match target {
        Some(e) => focus.set(e, FocusCause::Navigated),
        None => focus.clear(),
    }
}

fn report_menu_closed(on: On<Remove<MenuRootMarker>>, mut commands: Commands) {
    commands.trigger(MenuClosed { root: on.entity });
}

// ---------------------------------------------------------------------------
// Submenus
// ---------------------------------------------------------------------------

/// On a row with a submenu while a hover timer is running.
#[derive(Component, Debug, Clone, Copy)]
struct SubmenuPending {
    open: bool,
    /// `Time::elapsed_secs_f64` at which it fires.
    deadline: f64,
}

/// On a row: take the focus into its submenu as soon as it is open. Holds the
/// attempts left: a row is only focusable once visibility has propagated to
/// it, which is the frame after it spawned.
#[derive(Component, Debug, Clone, Copy)]
struct SubmenuFocusRequest(u8);

fn timings_for(
    entity: Entity,
    parents: &Query<&ChildOf>,
    timings: &Query<&SubmenuTimings>,
) -> SubmenuTimings {
    std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .find_map(|e| timings.get(e).ok().copied())
        .unwrap_or_default()
}

/// Close a submenu. If the focus is inside it, it moves to the row first:
/// a focus left dangling would read to Bevy as focus loss and close the root.
fn close_submenu(
    commands: &mut Commands,
    focus: Option<&mut InputFocus>,
    parents: &Query<&ChildOf>,
    item: Entity,
    popup: Entity,
) {
    if let Some(focus) = focus
        && let Some(focused) = focus.get()
        && (focused == popup || parents.iter_ancestors(focused).any(|a| a == popup))
    {
        focus.set(item, FocusCause::Navigated);
    }
    commands.entity(popup).try_despawn();
}

fn drive_submenus(
    time: Res<Time>,
    mut commands: Commands,
    mut focus: Option<ResMut<InputFocus>>,
    rows: Query<(
        Entity,
        &HasSubMenu,
        &Hovered,
        Has<InteractionDisabled>,
        Option<&OpenSubMenu>,
        Option<&SubmenuPending>,
        &ChildOf,
    )>,
    siblings: Query<&Hovered, With<TemperaMenuItem>>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    submenus: Query<(), With<SubMenuOf>>,
    timings: Query<&SubmenuTimings>,
) {
    let now = time.elapsed_secs_f64();
    for (item, sub, hovered, disabled, open, pending, parent) in &rows {
        let popup = open.and_then(OpenSubMenu::popup);
        // Keyboard focus inside the submenu keeps it open as much as the
        // pointer does.
        let focus_inside = popup.is_some_and(|popup| {
            focus
                .as_deref()
                .and_then(|f| f.get())
                .is_some_and(|f| f == popup || parents.iter_ancestors(f).any(|a| a == popup))
        });
        let hovered = (hovered.get() && !disabled) || focus_inside;
        let pending_open = pending.filter(|p| p.open);
        let timing = timings_for(item, &parents, &timings);
        // An open-now request (click, keyboard) is a pending open that is
        // already due; it does not need the pointer to be over the row.
        // A disabled row never opens, whoever asked.
        let open_due = !disabled && pending_open.is_some_and(|p| now >= p.deadline);

        match popup {
            None if hovered || open_due => {
                let deadline = pending_open.map_or(now + timing.open.as_secs_f64(), |p| p.deadline);
                if pending_open.is_none() {
                    commands.entity(item).insert(SubmenuPending {
                        open: true,
                        deadline,
                    });
                }
                if now >= deadline {
                    let depth = parents
                        .iter_ancestors(item)
                        .filter(|a| submenus.contains(*a))
                        .count() as u8
                        + 1;
                    open_submenu(&mut commands, item, sub, depth);
                    commands.entity(item).remove::<SubmenuPending>();
                }
            }
            None => {
                if pending.is_some() {
                    commands.entity(item).remove::<SubmenuPending>();
                }
            }
            Some(_) if hovered => {
                if pending.is_some() {
                    commands.entity(item).remove::<SubmenuPending>();
                }
            }
            Some(popup) => {
                // Moving to another row closes this submenu at once; leaving
                // the menu altogether waits out the close delay.
                let sibling_hovered = children
                    .get(parent.parent())
                    .into_iter()
                    .flat_map(|c| c.iter())
                    .any(|s| s != item && siblings.get(s).is_ok_and(Hovered::get));
                let deadline = if sibling_hovered {
                    now
                } else {
                    pending
                        .filter(|p| !p.open)
                        .map_or(now + timing.close.as_secs_f64(), |p| p.deadline)
                };
                if now >= deadline {
                    close_submenu(&mut commands, focus.as_deref_mut(), &parents, item, popup);
                    commands.entity(item).remove::<SubmenuPending>();
                } else if pending.is_none_or(|p| p.open) {
                    commands.entity(item).insert(SubmenuPending {
                        open: false,
                        deadline,
                    });
                }
            }
        }
    }
}

fn open_submenu(commands: &mut Commands, item: Entity, sub: &HasSubMenu, depth: u8) {
    let popup = commands
        .spawn((
            SubMenuOf(item),
            MenuPopup::default(),
            // Left `Closed` on purpose: see the module docs.
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            Popover {
                positions: submenu_placements(),
                window_margin: MENU_WINDOW_MARGIN,
            },
            OverrideClip,
            GlobalZIndex(MENU_Z_INDEX + i32::from(depth)),
            FocusPolicy::Block,
            Name::new("bevy_tempera::context_menu::submenu"),
            ChildOf(item),
        ))
        .id();
    commands.trigger(MenuLevelOpened {
        popup,
        items: sub.0.clone(),
        depth,
        parent_item: Some(item),
    });
}

/// `expanded` follows the submenu, for assistive technology.
fn sync_expanded_on_open(
    on: On<Add<SubMenuOf>>,
    links: Query<&SubMenuOf>,
    mut nodes: Query<&mut AccessibilityNode>,
) {
    if let Ok(link) = links.get(on.entity)
        && let Ok(mut node) = nodes.get_mut(link.0)
    {
        node.0.set_expanded(true);
    }
}

fn sync_expanded_on_close(
    on: On<Remove<SubMenuOf>>,
    links: Query<&SubMenuOf>,
    mut nodes: Query<&mut AccessibilityNode>,
) {
    if let Ok(link) = links.get(on.entity)
        && let Ok(mut node) = nodes.get_mut(link.0)
    {
        node.0.set_expanded(false);
    }
}

/// A click on a submenu row opens its submenu now, without waiting for hover.
/// Clicks inside the submenu bubble through the row and are ignored: it is
/// open already.
fn open_on_click(
    on: On<PointerClick>,
    rows: Query<Has<OpenSubMenu>, (With<HasSubMenu>, Without<InteractionDisabled>)>,
    time: Res<Time>,
    mut commands: Commands,
) {
    if let Ok(false) = rows.get(on.entity) {
        commands.entity(on.entity).insert(SubmenuPending {
            open: true,
            deadline: time.elapsed_secs_f64(),
        });
    }
}

/// Arrow right, Enter or Space on a focused submenu row opens the submenu and
/// takes the focus into it.
fn open_on_key(
    mut on: On<FocusedInput<KeyboardInput>>,
    rows: Query<(), (With<HasSubMenu>, Without<InteractionDisabled>)>,
    time: Res<Time>,
    mut commands: Commands,
) {
    // `focused_entity` is the entity being visited as the event bubbles.
    let row = on.focused_entity;
    let input = &on.input;
    if !rows.contains(row)
        || input.repeat
        || input.state != ButtonState::Pressed
        || !matches!(
            input.key_code,
            KeyCode::ArrowRight | KeyCode::Enter | KeyCode::Space
        )
    {
        return;
    }
    on.propagate(false);
    commands.entity(row).insert((
        SubmenuFocusRequest(FOCUS_ATTEMPTS),
        SubmenuPending {
            open: true,
            deadline: time.elapsed_secs_f64(),
        },
    ));
}

/// Arrow left inside a submenu closes it and returns the focus to its row.
fn close_on_arrow_left(
    mut on: On<FocusedInput<KeyboardInput>>,
    popups: Query<&SubMenuOf>,
    parents: Query<&ChildOf>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let popup = on.focused_entity;
    let Ok(&SubMenuOf(item)) = popups.get(popup) else {
        return;
    };
    let input = &on.input;
    if input.repeat || input.state != ButtonState::Pressed || input.key_code != KeyCode::ArrowLeft {
        return;
    }
    on.propagate(false);
    close_submenu(&mut commands, focus.as_deref_mut(), &parents, item, popup);
}

const FOCUS_ATTEMPTS: u8 = 4;

/// Move the focus into a submenu that was opened from the keyboard, once its
/// rows are focusable. Runs after visibility propagates, as Bevy's own
/// `menu_acquire_focus` does, and retries a few frames.
fn focus_requested_submenus(
    mut rows: Query<(Entity, &OpenSubMenu, &mut SubmenuFocusRequest)>,
    tab_navigation: TabNavigation,
    focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let Some(mut focus) = focus else { return };
    for (item, open, mut request) in &mut rows {
        let Some(popup) = open.popup() else { continue };
        if let Ok(first) = tab_navigation.initialize(popup, NavAction::First) {
            focus.set(first, FocusCause::Navigated);
            commands.entity(item).remove::<SubmenuFocusRequest>();
        } else if request.0 == 0 {
            commands.entity(item).remove::<SubmenuFocusRequest>();
        } else {
            request.0 -= 1;
        }
    }
}
