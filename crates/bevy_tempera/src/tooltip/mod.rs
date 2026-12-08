//! Tooltip — contextual help on hover.
//!
//! Add a [`Tooltip`] component to any UI node; on hover (after
//! `delay_ms`) the popup opens, with a small arrow pointing back, and it
//! closes on hover loss.
//!
//! The behaviour (hover timer, open/close, `Popover` placement, accessibility)
//! is `bevy_tempera_widgets`' [`tooltip`](bevy_tempera_widgets::tooltip) module and is
//! re-exported here. This module is the appearance: it reacts to
//! [`TooltipOpened`] by dressing the empty popup.
//!
//! Visuals follow shadcn's tooltip: inverted colors
//! (`bg-foreground`, `text-background`), 6px corner radius, 5px arrow.
//! Placement is Bevy's `Popover`: it flips (Top → Bottom → Right → Left for
//! `Auto`) when the preferred side doesn't fit the window.
//!
//! ## Composition
//!
//! - [`Tooltip`] — data on the anchor (from `bevy_tempera_widgets`)
//! - [`TooltipStyle`] — optional width and arrow settings on the anchor
//! - [`TooltipPopup`] — the popup, a child of the anchor
//! - [`TooltipArrow`] — marker on the arrow child
//!
//! ## Usage
//!
//! ```ignore
//! let button = spawn_button(&mut commands, &style, ButtonContent::text("Save"), ButtonVariant::Default);
//! commands.entity(button).insert(Tooltip::new("Save the project").shortcut(["⌘", "S"]).delay(250));
//! ```
//!
//! The anchor must be able to hold a child node (not a bare `Text`).

use bevy::prelude::*;

mod components;
mod spawn;
mod systems;

pub use bevy_tempera_widgets::tooltip::{
    DEFAULT_GAP, TOOLTIP_Z_INDEX, Tooltip, TooltipBehaviorPlugin, TooltipClosed, TooltipHover,
    TooltipOpen, TooltipOpened, TooltipPopup, TooltipPosition, TooltipSide, TooltipSystems,
    WINDOW_MARGIN, placements,
};
pub use components::{TooltipArrow, TooltipShortcutExt, TooltipStyle};

/// The tooltip's appearance. Needs `bevy_tempera_widgets::TemperaWidgetsPlugin`
/// (which [`TemperaPlugins`](crate::TemperaPlugins) adds first) for the
/// behaviour.
pub struct TooltipStylePlugin;

impl Plugin for TooltipStylePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<components::TooltipStyle>();
        app.register_type::<components::TooltipArrow>();
        if !app.is_plugin_added::<bevy_tempera_widgets::TemperaWidgetsPlugin>() {
            app.add_plugins(bevy_tempera_widgets::TemperaWidgetsPlugin);
        }
        app.add_observer(systems::dress_opened);
        app.add_systems(Update, systems::position_arrows.after(TooltipSystems::Open));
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
            .add_plugins(crate::theme::TemperaThemePlugin)
            .add_plugins(crate::kbd::KbdStylePlugin);
        app.update();

        let chord = crate::kbd::KbdChord::from(KeyCode::Comma);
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
        let popup = commands.spawn(Node::default()).id();
        super::spawn::dress_popup(
            &mut commands,
            popup,
            &Tooltip::new("Toggle").shortcut(chord.clone()),
            TooltipStyle::default(),
            &palette,
            &typography,
            &font,
            &metrics,
        );
        let reference = crate::kbd::spawn_kbd_with(
            &mut commands,
            chord,
            crate::kbd::KbdSpec {
                colors: crate::kbd::KbdColors::standard(&palette),
                repaint: crate::kbd::Repaint::FollowsPalette,
            },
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
