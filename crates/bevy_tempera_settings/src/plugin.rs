//! The plugin.

use bevy::prelude::*;

use crate::build::{
    SettingsBuildSystems, SettingsCloseIcon, SettingsTitle, build_settings, settings_need_build,
};
use crate::layout::SettingsLayout;
use crate::systems::{
    bodies_need_sync, repaint_sidebar, repaint_sidebar_surface, show_selected_body,
    sidebar_needs_repaint, sync_visibility,
};

/// A tabbed settings dialog.
///
/// Declare tabs by spawning them; this plugin builds a sidebar entry and a
/// body for each, and shows one at a time.
///
/// ```ignore
/// app.add_plugins(TemperaSettingsPlugin)
///     .insert_resource(SettingsTitle("Preferences".into()));
///
/// commands.spawn((SettingsTab, TabId::from("general"), TabLabel::from("General"), TabOrder(10)));
/// commands.spawn((SettingsTab, TabId::from("audio"), TabLabel::from("Audio"), TabOrder(20)));
/// ```
///
/// # Prerequisites
///
/// This plugin adds no Bevy plugin. The host supplies `ScrollAreaPlugin`
/// (part of `DefaultPlugins` through `UiWidgetsPlugins`), which makes each tab
/// body scroll, and `bevy_tempera::TemperaPlugins` for the dialog chrome and the
/// setting-row styling. `finish` panics with a message naming
/// `ScrollAreaPlugin` if it is missing.
pub struct TemperaSettingsPlugin;

impl Plugin for TemperaSettingsPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<crate::node::SettingsDialog>()
            .register_type::<crate::node::SettingsContentRow>()
            .register_type::<crate::node::SettingsSidebar>()
            .register_type::<crate::node::SidebarEntry>()
            .register_type::<crate::node::SettingsBody>()
            .register_type::<crate::node::SettingsOpen>()
            .register_type::<crate::tab::SettingsTab>()
            .register_type::<crate::tab::TabId>()
            .register_type::<crate::tab::TabLabel>()
            .register_type::<crate::tab::TabOrder>()
            .register_type::<crate::tab::TabIcon>()
            .register_type::<crate::tab::TabBody>()
            .register_type::<crate::node::SettingsSelfUpdate>()
            .register_type::<SettingsLayout>()
            .register_type::<SettingsTitle>()
            .register_type::<SettingsCloseIcon>()
            .init_resource::<SettingsLayout>()
            .init_resource::<SettingsTitle>()
            .init_resource::<SettingsCloseIcon>()
            .init_resource::<crate::node::SettingsSelfUpdate>();

        // The build runs in `Update` rather than `Startup` because it is
        // also the reconcile: a tab an extension declares on frame 900 has
        // to produce the same sidebar entry as one declared on frame 1. A
        // separate startup path would be a second implementation to keep in
        // step.
        app.add_systems(
            Update,
            build_settings
                .run_if(settings_need_build)
                .in_set(SettingsBuildSystems),
        )
        .add_systems(
            Update,
            (
                show_selected_body.run_if(bodies_need_sync),
                repaint_sidebar.run_if(sidebar_needs_repaint),
                // Only on the frames the theme moved — the surface has no
                // per-entity trigger of its own.
                repaint_sidebar_surface.run_if(bevy_tempera::theme::palette_changed),
                sync_visibility,
            )
                .after(SettingsBuildSystems),
        );
    }

    /// Checked after every plugin is built, so the order the host added them
    /// in does not matter.
    fn finish(&self, app: &mut App) {
        assert!(
            app.is_plugin_added::<bevy::ui_widgets::ScrollAreaPlugin>(),
            "TemperaSettingsPlugin requires DefaultPlugins (or UiWidgetsPlugins, or at \
             least bevy::ui_widgets::ScrollAreaPlugin): a settings tab body is a ScrollArea \
             and does not scroll without it",
        );
    }
}
