//! Colours and chrome for [`bevy_tempera_dock`], behind the `dock` feature.
//!
//! `bevy_tempera_dock` owns what the dock *does*: the layout tree, resize, drag,
//! persistence, page selection and section reconciliation. It has no colour and
//! no dependency on the theme. This module owns what it *looks like*, and reads
//! the state the dock emits:
//!
//! | Dock emits | Styled here |
//! |---|---|
//! | [`Hovered`](bevy::picking::hover::Hovered) on every `Divider` | [`DividerStyle`] — the hover tint |
//! | [`Checked`](bevy::ui::Checked) + `Hovered` on every `PageChip` | [`PageStripStyle`] — chip fills and glyph tint |
//! | `SectionBody` / `SectionRow` / `SectionRowLabel` / `SectionStack` | [`SectionStyle`] — padding, gaps, row height, label column |
//!
//! Add [`TemperaDockStylePlugin`] (it is in [`TemperaPlugins`](crate::TemperaPlugins)
//! when the feature is on) next to `bevy_tempera_dock::TemperaDockPlugin`. Without
//! it the dock still lays out and resizes; dividers are invisible, chips are
//! unpainted, and rows use the dock's fallback geometry.
//!
//! The dock's tokens-free geometry types stay in `bevy_tempera_dock`:
//! `DividerThickness`, `PageStripLayout` (axis, chip thickness, icon and label
//! size, end radius) and the section `Row` builder.

use bevy::prelude::*;

mod divider;
mod page_strip;
mod section;

pub use divider::{DividerStyle, hover_tint};
pub use page_strip::PageStripStyle;
pub use section::SectionStyle;

/// Paints `bevy_tempera_dock`: divider hover, page-strip chips, section cards.
///
/// Expects [`TemperaThemePlugin`](crate::theme::TemperaThemePlugin) (in
/// [`TemperaPlugins`](crate::TemperaPlugins)).
#[derive(Default)]
pub struct TemperaDockStylePlugin;

impl Plugin for TemperaDockStylePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<DividerStyle>()
            .register_type::<PageStripStyle>()
            .register_type::<SectionStyle>()
            .init_resource::<DividerStyle>();

        divider::build(app);
        page_strip::build(app);
        section::build(app);
    }
}
