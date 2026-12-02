//! Behaviour shared by the widgets that open a popup under a trigger
//! ([`dropdown`](crate::dropdown), [`select`](crate::select),
//! [`menu`](crate::menu)).
//!
//! Each used to carry its own copy of the same two observers, differing only in
//! which marker types they named. They are generic over those markers here, so
//! a fix lands once.

use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::events::PointerPress;
use bevy::prelude::*;
use bevy::ui_widgets::{MenuAction, MenuEvent};

/// Close every open `Popup` when a pointer press lands outside it.
///
/// Bevy's menu closes on focus loss, which a right-click does not cause, so
/// this is the one shared `PointerPress` observer per popup kind. A press on a
/// `Trigger` (the button that toggles the popup) is left to that button, and a
/// press inside a popup (or any descendant of one) is inside. Picking events
/// bubble; only the first hop (the original target) acts, and the press is not
/// consumed, so it still reaches whatever it landed on.
///
/// `REFOCUS` also sends `FocusRoot` first, so focus returns to the trigger
/// before the popup closes (what a select does).
pub(crate) fn dismiss_on_outside_press<
    Popup: Component,
    Trigger: Component,
    const REFOCUS: bool,
>(
    on: On<PointerPress>,
    popups: Query<Entity, With<Popup>>,
    triggers: Query<(), With<Trigger>>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    if on.event_target() != on.original_event_target() || popups.is_empty() {
        return;
    }
    let target = on.original_event_target();
    let mut chain = std::iter::once(target).chain(parents.iter_ancestors(target));
    if chain.any(|e| triggers.contains(e) || popups.contains(e)) {
        return;
    }
    for popup in &popups {
        if REFOCUS {
            commands.trigger(MenuEvent {
                source: popup,
                action: MenuAction::FocusRoot,
            });
        }
        commands.trigger(MenuEvent {
            source: popup,
            action: MenuAction::CloseAll,
        });
    }
}

/// The `CloseAll` and `FocusRoot` arms of a popup root's `MenuEvent` observer,
/// which dropdown and select share. Returns `true` when `on` was one of those
/// actions (and so was handled), `false` for `Open` / `Toggle`, which differ
/// per widget.
///
/// `root` is the entity being visited (`on.source`: `MenuEvent` bubbles).
pub(crate) fn close_or_refocus<Popup: Component, Trigger: Component>(
    on: &mut On<MenuEvent>,
    root: Entity,
    children: &Query<&Children>,
    popups: &Query<(), With<Popup>>,
    triggers: &Query<(), With<Trigger>>,
    parents: &Query<&ChildOf>,
    focus: &mut InputFocus,
    commands: &mut Commands,
) -> bool {
    match on.action {
        MenuAction::CloseAll => {
            on.propagate(false);
            let popup = children
                .get(root)
                .ok()
                .and_then(|c| c.iter().find(|c| popups.contains(*c)));
            if let Some(popup) = popup {
                // Bevy sends `FocusRoot` after `CloseAll` for Escape, with the
                // popup as its source: by then the popup is gone and the
                // event cannot bubble to the root. So refocus the trigger
                // here, before despawning, whatever order the events come in.
                if let Some(focused) = focus.get()
                    && (focused == popup || parents.iter_ancestors(focused).any(|a| a == popup))
                {
                    let trigger = children
                        .get(root)
                        .ok()
                        .and_then(|c| c.iter().find(|c| triggers.contains(*c)));
                    match trigger {
                        Some(t) => focus.set(t, FocusCause::Navigated),
                        None => focus.clear(),
                    }
                }
                commands.entity(popup).try_despawn();
            }
            true
        }
        MenuAction::FocusRoot => {
            let trigger = children
                .get(root)
                .ok()
                .and_then(|c| c.iter().find(|c| triggers.contains(*c)));
            if let Some(trigger) = trigger {
                on.propagate(false);
                focus.set(trigger, FocusCause::Navigated);
            }
            true
        }
        _ => false,
    }
}
