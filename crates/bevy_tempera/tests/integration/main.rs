//! All integration tests for `bevy_tempera`, linked as one binary.
//!
//! One test binary per crate keeps `cargo test` to a single Bevy link here
//! instead of one per file. Add new test files as modules below.

mod adversarial_menus;
mod adversarial_widgets;
mod button_alignment;
mod command_keyboard;
#[cfg(feature = "input")]
mod command_palette_input;
mod context_menu_placement;
#[cfg(feature = "dock")]
mod dock_section_containment;
#[cfg(feature = "dock")]
mod dock_strip_arrows;
mod layout_containment;
mod menu_repaint;
mod palette_repaints;
mod plugin_self_sufficiency;
mod select_dropdown;
mod support;
mod toast_layout;
mod tooltip_placement;
mod tree_row_dimmed;
mod window_resize;
