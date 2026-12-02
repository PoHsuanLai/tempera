//! Minimums as a layout constraint.
//!
//! [`PaneMinSize`] is mapped onto each node's `min_width` / `min_height` along
//! its parent split's axis, so taffy enforces it the way CSS enforces
//! `min-width` on a flex item: a pane stops shrinking at its minimum and the
//! siblings take what is left. When the minimums cannot all fit, the panes stay
//! at their minimums and the dock root (which clips) cuts off the overflow.
//!
//! The same walk totals the minimum the whole tree needs and writes it to the
//! root as [`DockMinSize`], for a host to copy into
//! `Window::resize_constraints`. The dock never touches a window itself.

use bevy::prelude::*;

use crate::build::ROOT_AXIS;
use crate::node::{
    Axis, Divider, DockNode, DockRoot, PaneMinSize, PaneSize, PaneVisibility, Split,
};

/// The smallest size, in logical pixels, the dock's current layout can be laid
/// out at without a pane falling under its [`PaneMinSize`].
///
/// Lives on the [`DockRoot`] and is kept up to date when a minimum, a pane's
/// visibility or the tree changes. Along a split it is the sum of the visible
/// children's minimums plus the visible dividers; across it, the largest
/// child's. A hidden pane (and its divider) contributes nothing, so collapsing
/// a pane lowers it.
///
/// The library only *reports* this. Window chrome is app policy, so a host
/// that wants the window to stop shrinking at this size copies it across:
///
/// ```
/// use bevy::prelude::*;
/// use bevy::window::PrimaryWindow;
/// use bevy_tempera_dock::DockMinSize;
///
/// fn raise_window_minimum(
///     dock: Single<&DockMinSize, Changed<DockMinSize>>,
///     mut window: Single<&mut Window, With<PrimaryWindow>>,
/// ) {
///     window.resize_constraints.min_width = dock.0.x;
///     window.resize_constraints.min_height = dock.0.y;
/// }
/// # let mut app = App::new();
/// # app.add_systems(Update, raise_window_minimum);
/// ```
#[derive(Component, Debug, Clone, Copy, PartialEq, Default, Reflect)]
#[reflect(Component, Default)]
pub struct DockMinSize(pub Vec2);

/// Whether the minimums need recomputing.
///
/// Anything that feeds the walk: a minimum or size edit, a visibility change,
/// the tree being rebuilt or reparented.
pub(crate) fn min_sizes_stale(
    changed: Query<
        (),
        Or<(
            Changed<PaneMinSize>,
            Changed<PaneVisibility>,
            Changed<PaneSize>,
            Changed<Children>,
            Added<DockNode>,
        )>,
    >,
    mut removed: RemovedComponents<PaneMinSize>,
) -> bool {
    // `read` must run to advance the cursor, so it is not short-circuited.
    let removed = removed.read().count() > 0;
    removed || !changed.is_empty()
}

type TreeQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static PaneVisibility,
        &'static PaneSize,
        Option<&'static PaneMinSize>,
        Option<&'static Split>,
        Option<&'static Children>,
    ),
    With<DockNode>,
>;

/// Write each node's `min_width`/`min_height` and the root's [`DockMinSize`].
pub(crate) fn apply_min_sizes(
    mut roots: Query<(&Children, &mut DockMinSize), With<DockRoot>>,
    tree: TreeQuery,
    dividers: Query<(), With<Divider>>,
    mut nodes: Query<&mut Node>,
) {
    let mut writes: Vec<(Entity, Axis, f32)> = Vec::new();
    for (children, mut total) in &mut roots {
        let size = children
            .iter()
            .find(|c| !dividers.contains(*c))
            .map_or(Vec2::ZERO, |c| {
                measure(c, ROOT_AXIS, &tree, &dividers, &nodes, &mut writes)
            });
        total.set_if_neq(DockMinSize(size));
    }

    for (entity, axis, px) in writes {
        let Ok(mut node) = nodes.get_mut(entity) else {
            continue;
        };
        let want = if px > 0.0 { Val::Px(px) } else { Val::Auto };
        // Compare first: a write through `Mut<Node>` re-runs layout.
        let current = match axis {
            Axis::Row => node.min_width,
            Axis::Column => node.min_height,
        };
        if current != want {
            match axis {
                Axis::Row => node.min_width = want,
                Axis::Column => node.min_height = want,
            }
        }
    }
}

/// The minimum `entity` needs, as `(width, height)`, queueing the `min_*`
/// write for it and everything below it.
///
/// `parent_axis` is the axis of the split the node sits in; its own minimum
/// applies along that axis only.
fn measure(
    entity: Entity,
    parent_axis: Axis,
    tree: &TreeQuery,
    dividers: &Query<(), With<Divider>>,
    nodes: &Query<&mut Node>,
    writes: &mut Vec<(Entity, Axis, f32)>,
) -> Vec2 {
    let Ok((visibility, size, min, split, children)) = tree.get(entity) else {
        return Vec2::ZERO;
    };
    if !visibility.is_shown() {
        // Collapsed: not laid out, so it holds no space and must not keep a
        // minimum that would reappear the moment it is shown.
        writes.push((entity, parent_axis, 0.0));
        return Vec2::ZERO;
    }

    let mut need = Vec2::ZERO;
    if let (Some(split), Some(children)) = (split, children) {
        for child in children.iter() {
            if dividers.contains(child) {
                // The divider's own node says whether it is currently shown.
                let thickness = nodes
                    .get(child)
                    .map_or(0.0, |n| match (&n.display, split.axis) {
                        (Display::None, _) => 0.0,
                        (_, Axis::Row) => px_of(n.width),
                        (_, Axis::Column) => px_of(n.height),
                    });
                need += along(split.axis, thickness);
            } else {
                let c = measure(child, split.axis, tree, dividers, nodes, writes);
                need = match split.axis {
                    Axis::Row => Vec2::new(need.x + c.x, need.y.max(c.y)),
                    Axis::Column => Vec2::new(need.x.max(c.x), need.y + c.y),
                };
            }
        }
    }

    // A pane's own floor joins whatever its children already need.
    let required = parent_axis.extent_of(need).max(min.map_or(0.0, |m| m.0));
    writes.push((entity, parent_axis, required));

    // A fixed node never shrinks, so it claims at least its size.
    let claimed = match size {
        PaneSize::Fixed(px) => required.max(*px),
        PaneSize::Flex(_) => required,
    };
    match parent_axis {
        Axis::Row => need.x = claimed,
        Axis::Column => need.y = claimed,
    }
    need
}

fn along(axis: Axis, extent: f32) -> Vec2 {
    match axis {
        Axis::Row => Vec2::new(extent, 0.0),
        Axis::Column => Vec2::new(0.0, extent),
    }
}

fn px_of(val: Val) -> f32 {
    match val {
        Val::Px(px) => px,
        _ => 0.0,
    }
}
