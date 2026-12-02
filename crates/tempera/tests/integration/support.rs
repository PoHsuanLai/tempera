//! Shared setup: the Bevy plugins a host supplies.
//!
//! tempera adds none of these itself. These helpers are the headless
//! equivalent of `DefaultPlugins` plus the host-owned plugins, so a test says
//! what it stands on instead of relying on a widget plugin to add it.

#![allow(dead_code)]

use bevy::input_focus::tab_navigation::TabNavigationPlugin;
use bevy::input_focus::{InputDispatchPlugin, InputFocusPlugin};
use bevy::prelude::*;
use bevy::ui_widgets::UiWidgetsPlugins;
use bevy_resvg::plugin::SvgPlugin;

/// `MinimalPlugins` plus the asset, image, text, input and picking stacks.
///
/// `ImagePlugin` registers `Assets<Image>`, which the SVG rasteriser writes
/// into; `TextPlugin` the fonts and clipboard text input reads;
/// `InteractionPlugin` the `HoverMap`.
pub fn headless_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::asset::AssetPlugin::default())
        .add_plugins(bevy::image::ImagePlugin::default())
        .add_plugins(bevy::text::TextPlugin)
        .add_plugins(bevy::input::InputPlugin)
        .add_plugins(bevy::picking::PickingPlugin)
        .add_plugins(bevy::picking::InteractionPlugin);
    app
}

/// What `DefaultPlugins` provides to tempera: focus, dispatch and Bevy's
/// headless widgets, plus the two resources a headless app lacks because
/// `UiPlugin` / `WindowPlugin` are absent.
pub fn bevy_prerequisites(app: &mut App) -> &mut App {
    app.init_resource::<bevy::ui::UiScale>()
        .add_message::<bevy::window::Ime>()
        .add_plugins((InputFocusPlugin, InputDispatchPlugin, UiWidgetsPlugins))
}

/// What the host adds on top of `DefaultPlugins`.
pub fn host_owned(app: &mut App) -> &mut App {
    app.add_plugins((
        TabNavigationPlugin,
        bevy::picking::cursor::CursorIconPlugin,
        SvgPlugin,
    ))
}

/// A headless app with everything a host supplies, ready for `TemperaPlugins`.
pub fn host_app() -> App {
    let mut app = headless_app();
    bevy_prerequisites(&mut app);
    host_owned(&mut app);
    app
}
