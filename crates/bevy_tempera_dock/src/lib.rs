#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
//! A recursive split-tree dock: panes, splits, dividers, resize, collapse and the
//! persisted shape of all four. It owns layout only and knows nothing about what a
//! pane contains.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use bevy_tempera_dock::{Axis, DockLayout, DockTree, TemperaDockPlugin};
//!
//! let mut app = App::new();
//! app.add_plugins(TemperaDockPlugin)
//!     .insert_resource(DockLayout::new(DockTree::split(
//!         Axis::Column,
//!         [
//!             DockTree::pane("title_bar").fixed(40.0),
//!             DockTree::split(
//!                 Axis::Row,
//!                 [
//!                     DockTree::pane("browser").flex(1.0),
//!                     DockTree::pane("center").flex(6.0),
//!                     DockTree::pane("inspector").flex(1.0).min_size(120.0),
//!                 ],
//!             )
//!             .flex(1.0),
//!         ],
//!     )));
//! ```
//!
//! # Key types
//!
//! - [`DockLayout`] / [`DockTree`]: the layout, declared as serializable data.
//! - [`TemperaDockPlugin`]: builds and reconciles the layout by pane id.
//! - [`Divider`], [`DividerThickness`]: resizable seams between siblings.
//! - [`page`]: several contents in one pane, one showing.
//!
//! # Things to know
//!
//! - Content finds its pane by string id and parents itself in; the dock never
//!   pushes content. An id that no longer exists is ignorable.
//! - There are no floating panes. A pane frame is `relative` + `clip`, so overlays
//!   can be absolutely positioned children of any pane.
//! - There are no colours here: dividers are invisible and page chips unpainted
//!   until `bevy_tempera`'s `dock` feature (`TemperaDockStylePlugin`) paints the
//!   state this crate emits (`Hovered` on a [`Divider`], `Checked` and `Hovered` on
//!   a [`PageChip`]).

#![forbid(unsafe_code)]

pub mod boundary;
pub mod build;
pub mod min_size;
pub mod mutate;
pub mod node;
pub mod page;
pub mod page_strip;
pub mod persist;
pub mod plugin;
pub mod registry;
pub mod resize;
pub mod section;
pub(crate) mod sync;
pub mod tree;
pub mod visibility;

pub use boundary::{Boundaries, PaneBoundary, declare_pane_boundaries};
pub use build::{DockBuildSystems, DockChipSystems};
pub use min_size::DockMinSize;
pub use mutate::{DockCommands, Side};
pub use node::{
    Axis, Divider, DockNode, DockRoot, Pane, PaneId, PaneMinSize, PaneSize, PaneVisibility, Split,
};
pub use page::{ActivePage, Page, PageIcon, PageId, PageLabel, PageOrder, page_is_active};
pub use page_strip::{PageChip, PageStrip, PageStripLayout, PageStrips};
pub use persist::ApplyError;
pub use plugin::TemperaDockPlugin;
pub use registry::{PaneRegistry, pane_exists};
pub use resize::DividerThickness;
pub use section::{
    Row, RowHeight, Section, SectionBody, SectionCell, SectionFrame, SectionId, SectionLabel,
    SectionOrder, SectionRow, SectionRowLabel, SectionStack, add_row,
};
pub use tree::{DockLayout, DockTree, TreeError};
