//! Shared test setup: the Bevy plugins a host supplies.
//!
//! tempera adds none of these itself, so every test that builds an `App` on
//! `MinimalPlugins` and runs a widget plugin has to say what it stands on. The
//! set is the headless equivalent of `DefaultPlugins` for the parts tempera
//! reads: input, focus and the headless widget behaviours. No window, no
//! renderer.

use bevy::input_focus::{InputDispatchPlugin, InputFocusPlugin};
use bevy::prelude::*;
use bevy::ui_widgets::UiWidgetsPlugins;
use bevy_resvg::plugin::SvgPlugin;

/// `MinimalPlugins` plus the asset, image, input and text stacks the widget
/// plugins reach for at build time.
pub(crate) fn headless_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::asset::AssetPlugin::default())
        .add_plugins(bevy::image::ImagePlugin::default())
        .add_plugins(bevy::input::InputPlugin)
        // Registers the window messages (`Ime`, focus, close) that Bevy's
        // widgets read; with no `winit` the primary window is just an entity.
        .add_plugins(bevy::window::WindowPlugin::default())
        .add_plugins(bevy::text::TextPlugin)
        .add_plugins(bevy::picking::PickingPlugin)
        .add_plugins(bevy::picking::InteractionPlugin)
        // Feathers' shaders load through the asset server; `RenderPlugin` would
        // register the type, and a headless app has none.
        .init_asset::<bevy::shader::Shader>();
    app
}

/// What `DefaultPlugins` provides to `TemperaPlugins`, for a headless app:
/// focus, dispatch and Bevy's headless widgets.
pub(crate) fn bevy_prerequisites(app: &mut App) -> &mut App {
    // `UiScale` is `UiPlugin`'s; the text-input systems in `UiWidgetsPlugins`
    // read it, and there is no `UiPlugin` in a headless app.
    app.init_resource::<bevy::ui::UiScale>().add_plugins((
        InputFocusPlugin,
        InputDispatchPlugin,
        UiWidgetsPlugins,
    ))
}

/// What the host adds on top of `DefaultPlugins`.
pub(crate) fn host_owned(app: &mut App) -> &mut App {
    app.add_plugins((
        // Feathers brings `TabNavigationPlugin` and `CursorIconPlugin`, and
        // the systems that paint `Theme*Color` from `UiTheme`.
        bevy_feathers::FeathersPlugins,
        SvgPlugin,
    ))
}

/// A headless app with everything a host supplies, ready for
/// `TemperaPlugins` or any widget plugin.
pub(crate) fn host_app() -> App {
    let mut app = headless_app();
    bevy_prerequisites(&mut app);
    host_owned(&mut app);
    app
}
