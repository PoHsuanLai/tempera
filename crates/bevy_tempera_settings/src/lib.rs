#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
//! A tabbed settings dialog: the chrome (a sidebar of tabs and a scrollable body),
//! and nothing that goes in it. This crate spawns an empty body per declared tab;
//! what each contains is the host's.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use bevy_tempera_settings::{TemperaSettingsPlugin, SettingsTab, TabId, TabLabel, TabOrder};
//!
//! let mut app = App::new();
//! app.add_plugins(TemperaSettingsPlugin);
//! app.world_mut().spawn((
//!     SettingsTab,
//!     TabId::from("general"),
//!     TabLabel::from("General"),
//!     TabOrder(10),
//! ));
//! ```
//!
//! The host supplies Bevy's plugins: it needs `ScrollAreaPlugin` (in
//! `DefaultPlugins`) and `bevy_tempera::TemperaPlugins`, and startup panics naming
//! what is missing.
//!
//! # Key types
//!
//! - [`SettingsTab`], [`TabId`], [`TabLabel`], [`TabOrder`]: a tab is an entity the
//!   host (or an extension) spawns.
//! - [`TabBodies`]: content finds its body by id and parents itself in.
//! - [`SettingsTabs`]: read or set the selected tab by [`TabId`].
//! - [`SettingsOpen`]: the host sets it; it is mirrored onto `Visibility`.
//! - [`SettingsSelfUpdate`]: insert `SettingsSelfUpdate(false)` before the dialog
//!   builds to receive tab-change proposals instead of having them applied.
//!
//! # Things to know
//!
//! - The sidebar is a vertical [`TabList`](bevy::ui_widgets::TabList) of
//!   [`SidebarEntry`] [`Tab`](bevy::ui_widgets::Tab)s; the selection is Bevy's
//!   [`SelectedTab`](bevy::ui_widgets::SelectedTab) on the [`SettingsSidebar`].
//!   Self-update is attached to this sidebar only, never globally.
//! - Closing is reported (`DialogDismissed`), not swallowed: the host clears
//!   [`SettingsOpen`].
//! - Preference values, persistence, form rows (`bevy_tempera::setting_row`) and
//!   opening the dialog are the host's.

#![forbid(unsafe_code)]

pub mod build;
pub mod layout;
pub mod node;
pub mod plugin;
pub mod registry;
mod systems;
pub mod tab;

pub use build::{
    SettingsBuildSystems, SettingsCloseIcon, SettingsStyle, SettingsTitle, ordered_tabs,
};
pub use layout::SettingsLayout;
pub use node::{
    SettingsBody, SettingsContentRow, SettingsDialog, SettingsOpen, SettingsSelfUpdate,
    SettingsSidebar, SidebarEntry,
};
pub use plugin::TemperaSettingsPlugin;
pub use registry::{SettingsTabs, TabBodies, tab_exists};
pub use tab::{SettingsTab, TabBody, TabIcon, TabId, TabLabel, TabOrder};
