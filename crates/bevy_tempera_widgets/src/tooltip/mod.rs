//! Tooltip behaviour: hover timing, open and close, placement, accessibility.
//!
//! Add a [`Tooltip`] to any UI node. The pointer entering the node starts a
//! [`TooltipHover`] timer; once `delay_ms` has passed a popup entity is
//! spawned as a **child of the anchor** and a [`TooltipOpened`] event fires on
//! the anchor. The pointer leaving despawns the popup and fires
//! [`TooltipClosed`]. Despawning the anchor takes the popup with it.
//!
//! This crate spawns an *empty* popup: no colours, no text, no sizes. It is
//! the styled layer's job to react to [`TooltipOpened`] and fill it in.
//!
//! ## What the popup carries
//!
//! - [`TooltipPopup`], the anchor's relationship to its popup, and [`TooltipSide`], the resolved side.
//! - Bevy's [`Popover`], so placement and edge flipping are Bevy's. The list
//!   of fall-backs comes from [`placements`].
//! - `AccessibilityNode` with `Role::Tooltip`.
//! - [`OverrideClip`] and a `GlobalZIndex`, so an `Overflow::clip` ancestor of
//!   the anchor (a list row, the command palette) does not clip the popup and
//!   the popup stacks above ordinary UI. Without `OverrideClip` the clip rect
//!   is inherited down the hierarchy and the tooltip is cut off.
//!
//! ## Limits
//!
//! `Popover` positions against its parent, so the anchor must be a node that
//! can hold a child node: wrap a bare `Text` or `ImageNode` in a container
//! before giving it a tooltip. `aria-describedby` is not set: `AccessibilityNode`
//! on the anchor belongs to whoever owns the anchor widget.

use accesskit::{Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerOut, PointerOver};
use bevy::prelude::*;
use bevy::ui::{ComputedNode, OverrideClip, UiGlobalTransform, UiSystems};
use bevy::ui_widgets::popover::{Popover, PopoverAlign, PopoverPlacement, PopoverSide};

/// Z-order of tooltip popups: above menus, below modals.
pub const TOOLTIP_Z_INDEX: i32 = 2000;

/// Gap between anchor and popup before the styled layer says otherwise.
pub const DEFAULT_GAP: f32 = 4.0;

/// How close to the window edge a popup may go.
pub const WINDOW_MARGIN: f32 = 4.0;

/// Preferred side of the anchor. `Auto` takes whichever side has room,
/// preferring `Top`, `Bottom`, `Right`, `Left`.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub enum TooltipPosition {
    /// Pick the side with the most room.
    #[default]
    Auto,
    /// Above the anchor.
    Top,
    /// Below the anchor.
    Bottom,
    /// Left of the anchor.
    Left,
    /// Right of the anchor.
    Right,
}

impl TooltipPosition {
    /// The side of the anchor the popup is on, if this is not `Auto`.
    pub fn side(self) -> Option<PopoverSide> {
        match self {
            Self::Auto => None,
            Self::Top => Some(PopoverSide::Top),
            Self::Bottom => Some(PopoverSide::Bottom),
            Self::Left => Some(PopoverSide::Left),
            Self::Right => Some(PopoverSide::Right),
        }
    }

    /// The concrete position for a [`PopoverSide`].
    pub fn from_side(side: PopoverSide) -> Self {
        match side {
            PopoverSide::Top => Self::Top,
            PopoverSide::Bottom => Self::Bottom,
            PopoverSide::Left => Self::Left,
            PopoverSide::Right => Self::Right,
        }
    }
}

/// Attach to a UI node to give it a tooltip. Data only: how it looks is the
/// styled layer's business.
#[derive(Component, Clone, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub struct Tooltip {
    /// The tooltip text.
    pub text: String,
    /// Display segments of a keyboard shortcut, e.g. `["⌘", "S"]`.
    pub shortcut: Option<Vec<String>>,
    /// Preferred side.
    pub position: TooltipPosition,
    /// Hover time before the tooltip opens, in milliseconds.
    pub delay_ms: u64,
}

impl Tooltip {
    /// A tooltip with this text, [`Auto`](TooltipPosition::Auto) placement and no delay.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            shortcut: None,
            position: TooltipPosition::Auto,
            delay_ms: 0,
        }
    }

    /// Show a shortcut, as display segments, beside the label.
    #[must_use]
    pub fn shortcut_chips(mut self, chips: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.shortcut = Some(chips.into_iter().map(Into::into).collect());
        self
    }

    /// Sets the preferred side.
    #[must_use]
    pub fn position(mut self, position: TooltipPosition) -> Self {
        self.position = position;
        self
    }

    /// Sets the hover delay in milliseconds.
    #[must_use]
    pub fn delay(mut self, ms: u64) -> Self {
        self.delay_ms = ms;
        self
    }
}

/// On an anchor while the pointer is over it. Inserted on `PointerOver`,
/// removed on `PointerOut`; the open system compares `started_at` (seconds of
/// `Time::elapsed_secs`) with the delay.
#[derive(Component, Clone, Copy, Debug, Reflect)]
#[reflect(Component)]
pub struct TooltipHover {
    /// `Time::elapsed_secs` when the pointer entered.
    pub started_at: f32,
}

/// On an anchor while its popup exists: the state marker for "open", and the
/// anchor's side of the [`TooltipPopup`] relationship.
///
/// Maintained by Bevy: it appears when a popup with `TooltipPopup { target }`
/// is spawned and disappears with it, so it cannot dangle.
#[derive(Component, Debug, PartialEq, Eq, Reflect)]
#[relationship_target(relationship = TooltipPopup)]
#[reflect(Component)]
pub struct TooltipOpen(Entity);

impl TooltipOpen {
    /// The open popup.
    pub fn popup(&self) -> Entity {
        self.0
    }
}

/// On the popup, a child of its anchor. `target` is the anchor: this is the
/// source side of a one-to-one relationship whose other side is
/// [`TooltipOpen`].
#[derive(Component, Debug, Reflect)]
#[relationship(relationship_target = TooltipOpen)]
#[reflect(Component)]
pub struct TooltipPopup {
    /// The anchor the popup belongs to.
    #[relationship]
    pub target: Entity,
}

/// On the popup: the side Bevy's `Popover` ended up on, once layout has run.
/// Never `Auto`. Styled layers read this to point an arrow.
///
/// A separate component because a relationship component is immutable and this
/// changes as the popup is re-placed.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Reflect)]
#[reflect(Component)]
pub struct TooltipSide(pub TooltipPosition);

/// Fired on the anchor when its popup has been spawned, empty.
#[derive(EntityEvent, Clone, Copy, Debug, Reflect)]
#[reflect(Event)]
pub struct TooltipOpened {
    /// The anchor.
    #[event_target]
    pub anchor: Entity,
    /// The popup that was spawned.
    pub popup: Entity,
}

/// Fired on the anchor when its popup is about to be despawned.
#[derive(EntityEvent, Clone, Copy, Debug, Reflect)]
#[reflect(Event)]
pub struct TooltipClosed {
    /// The anchor.
    #[event_target]
    pub anchor: Entity,
    /// The popup being despawned.
    pub popup: Entity,
}

/// Order command-shortcut resolvers `.before(TooltipSystems::Open)` so a hover
/// shows the current chord.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TooltipSystems {
    /// Opens the tooltip once its hover delay has passed.
    Open,
}

/// The `Popover` placements for a [`TooltipPosition`], first choice first.
/// Bevy takes the first that fits the window, else the least clipped.
pub fn placements(position: TooltipPosition, gap: f32) -> Vec<PopoverPlacement> {
    use PopoverAlign::{Center, End, Start};
    use PopoverSide::{Bottom, Left, Right, Top};
    let at = |side, align| PopoverPlacement { side, align, gap };
    match position.side() {
        None => vec![
            at(Top, Center),
            at(Bottom, Center),
            at(Right, Center),
            at(Left, Center),
            at(Top, Start),
            at(Top, End),
            at(Bottom, Start),
            at(Bottom, End),
        ],
        Some(side) => {
            let other = side.mirror();
            vec![
                at(side, Center),
                at(other, Center),
                at(side, Start),
                at(side, End),
            ]
        }
    }
}

/// Registers tooltip behaviour. Takes nothing from the host but Bevy's
/// `UiWidgetsPlugins` (which carries `PopoverPlugin`) and a UI layout pass.
pub struct TooltipBehaviorPlugin;

impl Plugin for TooltipBehaviorPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<TooltipPosition>();
        app.register_type::<Tooltip>();
        app.register_type::<TooltipHover>();
        app.register_type::<TooltipOpen>();
        app.register_type::<TooltipSide>();
        app.register_type::<TooltipPopup>();
        app.register_type::<TooltipOpened>();
        app.register_type::<TooltipClosed>();
        app.add_observer(on_hover_start)
            .add_observer(on_hover_end)
            .add_observer(on_popup_removed)
            .add_systems(Update, open_tooltips.in_set(TooltipSystems::Open))
            .add_systems(PostUpdate, resolve_side.in_set(UiSystems::PostLayout));
    }
}

fn on_hover_start(
    on: On<PointerOver>,
    time: Res<Time>,
    targets: Query<(), With<Tooltip>>,
    mut commands: Commands,
) {
    if targets.contains(on.entity) {
        commands.entity(on.entity).insert(TooltipHover {
            started_at: time.elapsed_secs(),
        });
    }
}

fn on_hover_end(
    on: On<PointerOut>,
    targets: Query<Option<&TooltipOpen>, With<Tooltip>>,
    mut commands: Commands,
) {
    let Ok(open) = targets.get(on.entity) else {
        return;
    };
    commands.entity(on.entity).remove::<TooltipHover>();
    if let Some(open) = open {
        let popup = open.popup();
        commands.trigger(TooltipClosed {
            anchor: on.entity,
            popup,
        });
        commands.entity(popup).try_despawn();
    }
}

/// A popup that goes away by any route clears its anchor's hover timer (the
/// open marker goes with the relationship itself): left behind, the timer is long past its delay and would
/// reopen the tooltip on the next frame. It reopens on the next pointer entry.
fn on_popup_removed(
    on: On<Remove<TooltipPopup>>,
    popups: Query<&TooltipPopup>,
    mut commands: Commands,
) {
    if let Ok(popup) = popups.get(on.entity) {
        commands.entity(popup.target).try_remove::<TooltipHover>();
    }
}

fn open_tooltips(
    time: Res<Time>,
    hovered: Query<(Entity, &Tooltip, &TooltipHover), Without<TooltipOpen>>,
    mut commands: Commands,
) {
    let now = time.elapsed_secs();
    for (anchor, tooltip, hover) in &hovered {
        let elapsed_ms = ((now - hover.started_at) * 1000.0) as u64;
        if elapsed_ms < tooltip.delay_ms {
            continue;
        }
        let popup = commands
            .spawn((
                TooltipPopup { target: anchor },
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
                Popover {
                    positions: placements(tooltip.position, DEFAULT_GAP),
                    window_margin: WINDOW_MARGIN,
                },
                OverrideClip,
                GlobalZIndex(TOOLTIP_Z_INDEX),
                AccessibilityNode(AccessNode::new(Role::Tooltip)),
                Pickable::IGNORE,
                Name::new("bevy_tempera::tooltip::popup"),
                ChildOf(anchor),
            ))
            .id();
        commands.trigger(TooltipOpened { anchor, popup });
    }
}

/// Which side of its anchor did `Popover` put the popup on? Bevy does not
/// say, so compare centres, normalised by the two half-extents.
fn resolve_side(
    popups: Query<(
        Entity,
        &TooltipPopup,
        Option<&TooltipSide>,
        &ComputedNode,
        &UiGlobalTransform,
    )>,
    mut commands: Commands,
    anchors: Query<(&ComputedNode, &UiGlobalTransform), Without<TooltipPopup>>,
) {
    for (entity, popup, current, node, transform) in &popups {
        let Ok((anchor_node, anchor_transform)) = anchors.get(popup.target) else {
            continue;
        };
        let delta = transform.translation - anchor_transform.translation;
        let reach = (node.size() + anchor_node.size()) * 0.5;
        if reach.x <= 0.0 || reach.y <= 0.0 {
            continue;
        }
        let side = if (delta.y / reach.y).abs() >= (delta.x / reach.x).abs() {
            if delta.y < 0.0 {
                TooltipPosition::Top
            } else {
                TooltipPosition::Bottom
            }
        } else if delta.x < 0.0 {
            TooltipPosition::Left
        } else {
            TooltipPosition::Right
        };
        if current != Some(&TooltipSide(side)) {
            commands.entity(entity).insert(TooltipSide(side));
        }
    }
}

#[cfg(test)]
mod tests;
