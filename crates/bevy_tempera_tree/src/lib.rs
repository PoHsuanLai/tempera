#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
//! A tree view's hierarchy, expansion and filtering. It computes the visible rows
//! and spawns nothing; the row is drawn by somebody else.
//!
//! ```ignore
//! for row in visible_rows(&nodes, &state, query) {
//!     let spec = TreeRowSpec::new(name_of(row.item)).depth(row.depth);
//!     spawn_tree_row(&mut commands, &style, spec);
//! }
//! ```
//!
//! # Key types
//!
//! - [`visible_rows`]: a pure function returning a flat `Vec<VisibleRow>` in render
//!   order. Toggling a group re-emits the list (see [`visible`]).
//! - [`item`]: hierarchy is read off components the host puts on its own entities,
//!   including [`GroupId`] and [`ParentGroup`]; it is not declared up front.
//! - [`state`]: expansion is persisted as deviations from each group's default.
//!
//! # Things to know
//!
//! - A duplicate [`GroupId`] or a [`ParentGroup`] cycle is detected while walking:
//!   [`visible_rows`] warns and drops the offending row.
//! - A section is just a root group.
//! - Icons, badges, sibling order policy, drag, context menus, activation, the
//!   search field and keyboard navigation are not here.

pub mod filter;
pub mod item;
pub mod persist;
pub mod query;
pub mod state;
pub mod visible;

pub use filter::{FilterNode, matches, surviving};
pub use item::{DefaultOpen, GroupId, ParentGroup, TreeId, TreeItem, TreeName};
pub use persist::ApplyError;
pub use query::TreeQuery;
pub use state::{FORMAT_VERSION, TreeState};
pub use visible::{
    RowOrder, TreeNode, VisibleRow, groups_first_then_name, visible_rows, visible_rows_by,
};

/// Registers this crate's components for reflection (scenes, inspectors).
///
/// The crate spawns and schedules nothing, so adding this is optional: it only
/// makes [`TreeItem`], [`TreeId`], [`TreeName`], [`GroupId`], [`ParentGroup`],
/// [`DefaultOpen`] and [`TreeState`] known to the type registry.
pub struct TemperaTreePlugin;

impl bevy::app::Plugin for TemperaTreePlugin {
    fn build(&self, app: &mut bevy::app::App) {
        app.register_type::<TreeItem>()
            .register_type::<TreeId>()
            .register_type::<TreeName>()
            .register_type::<GroupId>()
            .register_type::<ParentGroup>()
            .register_type::<DefaultOpen>()
            .register_type::<TreeState>();
    }
}
