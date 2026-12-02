//! Tooltip — contextual help on hover.
//!
//! Add a [`Tooltip`] component to any UI node; on hover (after
//! `delay_ms`) tempera spawns a styled popup anchored to the node,
//! with a small arrow pointing back. Despawns on hover loss.
//!
//! Visuals follow shadcn's tooltip: inverted colors
//! (`bg-foreground`, `text-background`), 6px corner radius, 5px arrow.
//! Position auto-flips (Top → Bottom → Right → Left) if the preferred
//! side doesn't fit, matching armas.
//!
//! ## Composition
//!
//! - [`Tooltip`] — config on the target entity
//! - [`TooltipPopup`] — marker on the spawned popup; carries the
//!   target Entity so the sync system can re-anchor each frame
//! - [`TooltipArrow`] — marker on the arrow child
//!
//! ## Usage
//!
//! ```ignore
//! let button = spawn_button(&mut commands, &style, ButtonContent::text("Save"), ButtonVariant::Default);
//! commands.entity(button).insert(Tooltip::new("Save the project (⌘S)").delay(250));
//! ```

use bevy::prelude::*;

use crate::theme::ThemePlugin;

mod components;
mod spawn;
mod systems;

pub use components::{Tooltip, TooltipArrow, TooltipHover, TooltipPopup, TooltipPosition};

/// Systems that build tooltip popups. Order command-shortcut resolvers
/// `.before(TooltipSystems::Open)` so a hover shows the current chord.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TooltipSystems {
    Open,
}

pub struct TooltipPlugin;

impl Plugin for TooltipPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<ThemePlugin>() {
            app.add_plugins(ThemePlugin);
        }
        app.add_observer(systems::on_hover_start);
        app.add_observer(systems::on_hover_end);
        app.add_systems(
            Update,
            (
                systems::open_tooltips.in_set(TooltipSystems::Open),
                systems::sync_popup_positions,
            )
                .chain(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tooltips_caps_are_the_same_shape_as_any_other() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::asset::AssetPlugin::default())
            .add_plugins(bevy::text::TextPlugin)
            .add_plugins(crate::kbd::KbdPlugin);
        app.update();

        let chord = crate::kbd::KbdChord::from(KeyCode::Comma);
        let target = app.world_mut().spawn(Node::default()).id();

        type PopupParams<'w, 's> = (
            Commands<'w, 's>,
            Res<'w, crate::theme::ColorPalette>,
            Res<'w, crate::theme::Typography>,
            Res<'w, crate::theme::FontHandle>,
            Res<'w, crate::theme::Tokens>,
        );
        let world = app.world_mut();
        let mut state: bevy::ecs::system::SystemState<PopupParams> =
            bevy::ecs::system::SystemState::new(world);
        let (mut commands, palette, typography, font, tokens) =
            state.get(world).expect("params validate");
        let metrics = super::spawn::TooltipMetrics::from(&tokens);
        super::spawn::spawn_popup(
            &mut commands,
            target,
            &Tooltip::new("Toggle").shortcut(chord.clone()),
            Vec2::ZERO,
            Vec2::ZERO,
            Vec2::new(800.0, 600.0),
            &palette,
            &typography,
            &font,
            &metrics,
        );
        let reference = crate::kbd::spawn_kbd_in(
            &mut commands,
            chord,
            crate::kbd::KbdColors::standard(&palette),
            crate::kbd::Repaint::FollowsPalette,
            &font,
            &typography,
        );
        state.apply(world);
        app.update();

        let want = {
            let world = app.world();
            let cap = world.get::<Children>(reference).expect("caps")[0];
            world.get::<Node>(cap).unwrap().clone()
        };

        let popup_caps: Vec<Node> = {
            let reference_caps: Vec<Entity> = app
                .world()
                .get::<Children>(reference)
                .expect("caps")
                .iter()
                .collect();
            let world = app.world_mut();
            let mut q = world.query_filtered::<Entity, With<crate::kbd::KbdCap>>();
            let all: Vec<Entity> = q.iter(world).collect();
            all.into_iter()
                .filter(|e| !reference_caps.contains(e))
                .map(|e| world.get::<Node>(e).unwrap().clone())
                .collect()
        };

        assert!(
            !popup_caps.is_empty(),
            "the popup rendered no keycaps at all"
        );
        for got in popup_caps {
            assert_eq!(
                got.padding, want.padding,
                "the tooltip is not using the shared keycap renderer"
            );
            assert_eq!(
                got.min_width, want.min_width,
                "a tooltip cap missed the alignment floor"
            );
            assert_eq!(got.border, want.border);
            assert_eq!(got.border_radius, want.border_radius);
        }
    }
}
