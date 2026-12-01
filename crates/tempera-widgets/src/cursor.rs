//! Cursor-on-hover integration, backed by Bevy's built-in
//! [`bevy::picking::cursor::CursorIconPlugin`].
//!
//! Widgets attach [`EntityCursor::System`] directly; Bevy handles walking
//! `ChildOf` ancestors, multi-window cursor icons, [`DefaultCursor`], and
//! [`OverrideCursor`] without touching `PrimaryWindow`.

pub use bevy::picking::cursor::{CursorIconPlugin, DefaultCursor, EntityCursor, OverrideCursor};
pub use bevy::window::SystemCursorIcon;

/// Standard pointer (hand) cursor for clickable/interactive widgets.
#[must_use]
pub const fn pointer() -> EntityCursor {
    EntityCursor::System(SystemCursorIcon::Pointer)
}

/// Standard text (I-beam) cursor for text-input widgets.
#[must_use]
pub const fn text() -> EntityCursor {
    EntityCursor::System(SystemCursorIcon::Text)
}
