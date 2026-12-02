//! Keeping the declared [`DockLayout`] in step with the live tree.
//!
//! The live [`PaneSize`] / [`PaneVisibility`] components are the truth for
//! what the user arranged: a divider drag writes them directly, and a host
//! shows or hides a pane by inserting one. [`DockLayout`] is what
//! [`capture`](DockLayout::capture) saves and what the next rebuild is built
//! from. If the two disagree, a save writes stale sizes and the next unrelated
//! [`DockCommands`](crate::DockCommands) edit rebuilds from the tree and
//! silently undoes the drag.
//!
//! # Why a write-back and not "capture from live components"
//!
//! Deriving the saved tree from components would fix `capture` but not the
//! rebuild, which also reads the layout. Writing the live values back fixes
//! both with one rule: the layout is never staler than the last frame.
//!
//! The write-back bypasses change detection. A drag is a *result* of the live
//! tree, not a request to rebuild it; flagging the layout would despawn the
//! divider mid-drag. A host that saves on `DockLayout` changes should save on
//! its own cadence (for example on drag end) or call
//! [`capture`](DockLayout::capture) when it needs the value.

use bevy::prelude::*;

use crate::node::{Divider, DockNode, DockRoot, PaneId, PaneSize, PaneVisibility};
use crate::tree::{DockLayout, DockTree};

type LiveNodes<'w, 's> = Query<
    'w,
    's,
    (
        &'static PaneSize,
        &'static PaneVisibility,
        Option<&'static PaneId>,
        Option<&'static Children>,
    ),
    With<DockNode>,
>;

/// Copy live sizes and visibility into [`DockLayout`] when any changed.
pub(crate) fn sync_layout_from_live(
    mut layout: ResMut<DockLayout>,
    changed: Query<
        (),
        (
            With<DockNode>,
            Or<(Changed<PaneSize>, Changed<PaneVisibility>)>,
        ),
    >,
    roots: Query<&Children, With<DockRoot>>,
    nodes: LiveNodes,
    dividers: Query<(), With<Divider>>,
) {
    // A pending layout change is about to rebuild the live tree from the
    // declared one; the declared one wins this frame.
    if changed.is_empty() || layout.is_changed() {
        return;
    }
    let Some(top) = roots.iter().find_map(|c| c.first().copied()) else {
        return;
    };
    let mut updated = layout.root.clone();
    if sync_node(&mut updated, top, &nodes, &dividers) {
        layout.bypass_change_detection().root = updated;
    }
}

/// Returns whether `tree` was altered.
fn sync_node(
    tree: &mut DockTree,
    entity: Entity,
    nodes: &LiveNodes,
    dividers: &Query<(), With<Divider>>,
) -> bool {
    let Ok((live_size, live_vis, live_id, live_children)) = nodes.get(entity) else {
        return false;
    };
    let mut dirty = false;
    match tree {
        DockTree::Pane {
            id,
            size,
            visibility,
            ..
        } => {
            if live_id.is_some_and(|l| l != id) {
                return false;
            }
            if size != live_size {
                *size = *live_size;
                dirty = true;
            }
            if visibility != live_vis {
                *visibility = *live_vis;
                dirty = true;
            }
        }
        DockTree::Split { size, children, .. } => {
            if size != live_size {
                *size = *live_size;
                dirty = true;
            }
            let live: Vec<Entity> = live_children
                .into_iter()
                .flat_map(|c| c.iter())
                .filter(|c| !dividers.contains(*c))
                .collect();
            // A mismatch means a rebuild is pending; leave the tree alone.
            if live.len() == children.len() {
                for (child, entity) in children.iter_mut().zip(live) {
                    dirty |= sync_node(child, entity, nodes, dividers);
                }
            }
        }
    }
    dirty
}
