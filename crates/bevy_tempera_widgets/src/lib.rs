#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
//! Unstyled behaviour for `bevy_ui` widgets.
//!
//! This crate is to tempera what `bevy_ui_widgets` is to Bevy: the part of a
//! widget that is not its appearance. The styled widgets live in the `bevy_tempera`
//! crate, which plays the role of `bevy_feathers`.
//!
//! ## Rules
//!
//! 1. **Behaviour only.** State markers, input handling, events and
//!    accessibility. No colours, no sizes, no theme: this crate does not
//!    depend on `bevy_tempera_theme` or `bevy_tempera`, so reading a palette from here
//!    is a compile error. A test enforces the dependency direction.
//! 2. **Prefer Bevy.** If `bevy_ui_widgets`, `bevy_input_focus`,
//!    `bevy_picking` or `bevy_a11y` already has it, use it. Reuse Bevy's state
//!    markers (`Checked`, `Pressed`, `Hovered`, `InteractionDisabled`) before
//!    inventing one.
//! 3. **Widgets propose, the app decides.** A widget emits `Activate` or
//!    `ValueChange<T>` (or its own entity event) and never applies the change
//!    itself. Applying it is an opt-in `*_self_update` observer the app adds;
//!    this crate never registers one globally.
//! 4. **No app policy.** Matching, sorting, persistence and file I/O belong to
//!    the app.
//!
//! ## Plugins
//!
//! [`TemperaWidgetsPlugin`] is the single entry point. Like
//! `UiWidgetsPlugins`, it never adds a Bevy plugin on the host's behalf.

pub mod card;
pub mod command;
pub mod directional;
pub mod dropdown;
pub mod menu;
pub mod number_field;
mod popup;
pub mod select;
pub mod toast;
pub mod tooltip;

use bevy::app::{App, Plugin};
use bevy::ecs::component::Component;
use bevy::ecs::reflect::ReflectComponent;
use bevy::reflect::{Reflect, std_traits::ReflectDefault};

/// Opt one widget out of a *global* self-update observer.
///
/// Put it on a widget whose owner applies its changes itself, so that a host
/// which registers the global `*_self_update` observers (the `bevy_tempera` crate's
/// `TemperaSelfUpdatePlugin`) leaves it alone. Only `bevy_tempera`'s
/// `tablist_self_update` checks for it (on the event's source); the other
/// observers apply to every widget of their kind.
#[derive(Component, Reflect, Clone, Copy, Debug, Default)]
#[reflect(Component, Default)]
pub struct SelfUpdateOptOut;

/// Registers the behaviour of every widget in this crate: card, command
/// palette, dropdown, menu (context menu and submenus), number field, select,
/// toast and tooltip.
///
/// [`directional::ArrowKeyNavigationPlugin`] is not included: arrow-key
/// bindings are the host's call.
#[derive(Default)]
pub struct TemperaWidgetsPlugin;

impl Plugin for TemperaWidgetsPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<SelfUpdateOptOut>();
        app.add_plugins((
            card::CardBehaviorPlugin,
            command::CommandBehaviorPlugin,
            dropdown::DropdownBehaviorPlugin,
            menu::MenuBehaviorPlugin,
            number_field::NumberFieldBehaviorPlugin,
            select::SelectBehaviorPlugin,
            toast::ToastBehaviorPlugin,
            tooltip::TooltipBehaviorPlugin,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_can_be_added_to_an_empty_app() {
        App::new().add_plugins(TemperaWidgetsPlugin);
    }
}
