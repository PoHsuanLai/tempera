//! Shared setup: the Bevy plugins a host supplies.
//!
//! tempera adds none of these itself. These helpers are the headless
//! equivalent of `DefaultPlugins` plus the host-owned plugins, so a test says
//! what it stands on instead of relying on a widget plugin to add it.

#![allow(dead_code)]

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
        .add_plugins(bevy::picking::InteractionPlugin)
        // Feathers' shaders load through the asset server; `RenderPlugin` would
        // register the type, and a headless app has none.
        .init_asset::<bevy::shader::Shader>();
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
        // Feathers brings `TabNavigationPlugin` and `CursorIconPlugin`, and
        // the systems that paint `Theme*Color` from `UiTheme`.
        bevy_feathers::FeathersPlugins,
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

// ---------------------------------------------------------------------------
// Real layout, with a window
// ---------------------------------------------------------------------------

use bevy::app::{HierarchyPropagatePlugin, PropagateSet};
use bevy::camera::visibility::VisibilityPlugin;
use bevy::camera::{Camera, Camera2d, ComputedCameraValues, RenderTargetInfo, Viewport};
use bevy::ui::ui_surface::UiSurface;
use bevy::ui::update::propagate_ui_target_cameras;
use bevy::ui::{ComputedUiRenderTargetInfo, ComputedUiTargetCamera, ui_layout_system};
use bevy::window::{PrimaryWindow, Window};

/// Marks the camera [`layout_host`] spawns, so [`resize_window`] can find it.
#[derive(Component)]
pub struct HarnessCamera;

/// [`host_app`] plus a real `bevy_ui` layout pass and visibility propagation,
/// laid out against a `Window` of `width x height` logical pixels at `scale`.
///
/// There is no renderer, so no `camera_system` derives the camera's target
/// from the window the way a windowed app does; [`resize_window`] does that
/// one step by hand (physical size and scale factor straight off the
/// `Window`'s resolution). Everything downstream of it — `UiScale`-aware
/// layout, `ComputedNode`, `UiGlobalTransform`, `InheritedVisibility` — is
/// Bevy's own, which is what directional navigation and popover placement
/// read.
pub fn layout_host(width: f32, height: f32, scale: f32) -> App {
    let mut app = host_app();
    // `VisibilityPlugin` also schedules mesh-bounds systems that read these
    // two asset stores; nothing here has a mesh, but the systems still ask.
    app.init_asset::<bevy::mesh::Mesh>()
        .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>();
    app.add_plugins(VisibilityPlugin)
        .add_plugins(HierarchyPropagatePlugin::<ComputedUiTargetCamera>::new(
            PostUpdate,
        ))
        .add_plugins(HierarchyPropagatePlugin::<ComputedUiRenderTargetInfo>::new(
            PostUpdate,
        ));
    app.init_resource::<UiSurface>();
    app.init_resource::<bevy::text::RemSize>();
    app.init_resource::<bevy::text::TextPipeline>();
    app.init_resource::<bevy::text::FontCx>();
    app.init_resource::<bevy::text::ScaleCx>();
    app.init_resource::<bevy::transform::StaticTransformOptimizations>();
    app.add_systems(
        PostUpdate,
        (ApplyDeferred, propagate_ui_target_cameras, ui_layout_system).chain(),
    );
    app.configure_sets(
        PostUpdate,
        PropagateSet::<ComputedUiTargetCamera>::default()
            .after(propagate_ui_target_cameras)
            .before(ui_layout_system),
    );
    app.configure_sets(
        PostUpdate,
        PropagateSet::<ComputedUiRenderTargetInfo>::default()
            .after(propagate_ui_target_cameras)
            .before(ui_layout_system),
    );
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.world_mut().spawn((
        Camera2d,
        Camera {
            computed: ComputedCameraValues::default(),
            ..default()
        },
        HarnessCamera,
    ));
    resize_window(&mut app, width, height, scale);
    app
}

/// Change the primary window's logical resolution and scale factor, point the
/// camera at the new physical size, and run a frame.
pub fn resize_window(app: &mut App, width: f32, height: f32, scale: f32) {
    let physical = {
        let mut windows = app
            .world_mut()
            .query_filtered::<&mut Window, With<PrimaryWindow>>();
        let mut window = windows
            .single_mut(app.world_mut())
            .expect("one primary window");
        // Override first: changing the override keeps the *physical* size and
        // moves the logical one, so `set` after it is what pins the logical size.
        window.resolution.set_scale_factor_override(Some(scale));
        window.resolution.set(width, height);
        (
            window.resolution.physical_size(),
            window.resolution.scale_factor(),
        )
    };
    let mut cameras = app
        .world_mut()
        .query_filtered::<&mut Camera, With<HarnessCamera>>();
    let mut camera = cameras
        .single_mut(app.world_mut())
        .expect("one harness camera");
    camera.computed.target_info = Some(RenderTargetInfo {
        physical_size: physical.0,
        scale_factor: physical.1,
    });
    camera.viewport = Some(Viewport {
        physical_size: physical.0,
        ..default()
    });
    app.update();
}
