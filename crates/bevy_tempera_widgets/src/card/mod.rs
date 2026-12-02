//! Card behaviour: a header that is a Bevy `Checkbox`, and a body it shows or
//! hides.
//!
//! The collapse state is Bevy's `Checked` on the [`CardHeader`] — checked means
//! expanded — exactly as `bevy_feathers`' disclosure toggle does it. The
//! header is a `Checkbox`, so a click, Enter or Space on it proposes
//! `ValueChange<bool>` (the new expanded state) and changes nothing; the app
//! writes `Checked`, or opts in to Bevy's `checkbox_self_update` (part of
//! `TemperaSelfUpdatePlugin` in the `bevy_tempera` crate).
//!
//! ```text
//! Card
//! ├── CardHeader      Checkbox; Checked = expanded; accessible `expanded`
//! └── CardBody        Display::Flex when expanded, Display::None when not
//! ```
//!
//! ## What is always on
//!
//! [`CardBehaviorPlugin`] runs one small system that mirrors the header's
//! `Checked` onto the body's `Display` (and onto the header's accessible
//! `expanded`). That is *presentation of state*, not policy: it decides nothing
//! and changes nothing the app did not already decide by writing `Checked`.
//! Collapsing sets `Display` and nothing else, so the body keeps its children,
//! its layout and any widget state inside across a collapse and re-expand.
//!
//! No accordion behaviour: closing one card never closes another. That is a
//! property of the panel, which can observe the `ValueChange<bool>`s.

use accesskit::{Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::reflect::Reflect;
use bevy::ui::Checked;
use bevy::ui_widgets::Checkbox;

#[cfg(test)]
mod tests;

/// A titled panel with a collapsible body. Its children are one [`CardHeader`]
/// and one [`CardBody`].
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
pub struct Card;

/// The clickable strip holding a card's title and chevron: a Bevy `Checkbox`
/// whose `Checked` means the card is expanded. Child of the [`Card`].
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
#[require(Checkbox, TabIndex(0), AccessibilityNode(header_node()))]
pub struct CardHeader;

/// The part a collapse hides. Child of the [`Card`].
///
/// Its `Display` is the only thing collapsing touches.
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
pub struct CardBody;

/// The header is a button that expands or collapses, not a checkbox, to
/// assistive technology.
fn header_node() -> AccessNode {
    let mut node = AccessNode::new(Role::Button);
    node.set_expanded(false);
    node
}

/// Registers the card behaviour: the mirror of `Checked` onto the body.
#[derive(Default)]
pub struct CardBehaviorPlugin;

impl Plugin for CardBehaviorPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Card>()
            .register_type::<CardHeader>()
            .register_type::<CardBody>()
            .add_systems(Update, mirror_expanded);
    }
}

/// Show or hide each card's body to match its header's `Checked`, and tell
/// assistive technology.
///
/// Runs unfiltered rather than on `Changed<Checked>`, because **`Changed` does
/// not fire when a component is removed** — and collapsing a card *is* a
/// removal. Affordable because every write compares first, so a settled card
/// costs a few comparisons and marks nothing dirty (`bevy_ui` gates its taffy
/// upload on `Ref<Node>::is_changed()`, which a `DerefMut` sets whether or not
/// the value moved).
fn mirror_expanded(
    cards: Query<&Children, With<Card>>,
    mut headers: Query<(Has<Checked>, &mut AccessibilityNode), With<CardHeader>>,
    mut bodies: Query<&mut Node, With<CardBody>>,
) {
    for kids in &cards {
        let mut expanded = None;
        for child in kids.iter() {
            if let Ok((checked, mut node)) = headers.get_mut(child) {
                expanded = Some(checked);
                if node.0.is_expanded() != Some(checked) {
                    node.0.set_expanded(checked);
                }
            }
        }
        // A card without a header has no state to mirror: leave its body be.
        let Some(expanded) = expanded else { continue };
        let want = if expanded {
            Display::Flex
        } else {
            Display::None
        };
        for child in kids.iter() {
            if let Ok(mut node) = bodies.get_mut(child)
                && node.display != want
            {
                node.display = want;
            }
        }
    }
}
