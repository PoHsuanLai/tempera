use bevy::prelude::*;
use bevy::reflect::Reflect;

// The behaviour components ([`Toast`], [`ToastState`], …) live in
// `bevy_tempera_widgets::toast` and are re-exported from the parent module.

/// Marker on a toast that has been given its body (the styled node tree).
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
pub struct ToastStyled;

/// The absolutely positioned node the stack hangs from. It sits at the corner
/// named by [`ToastPosition`] and every toast is a child of it, so nothing
/// needs the window's size: the render target is the UI root's own.
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
pub struct ToastStackRoot;

/// The text node showing a toast's message. A descendant of its toast.
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
pub struct ToastMessageText;

/// The text node showing a toast's title. A descendant of its toast.
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
pub struct ToastTitleText;

/// The fill of a toast's progress bar. A descendant of its toast.
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
pub struct ToastProgressFill;

/// Where on the render target toasts stack. Defaults to bottom-right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum ToastPosition {
    /// Top-left corner.
    TopLeft,
    /// Top edge, centred.
    TopCenter,
    /// Top-right corner.
    TopRight,
    /// Bottom-left corner.
    BottomLeft,
    /// Bottom edge, centred.
    BottomCenter,
    /// Bottom-right corner (the default).
    #[default]
    BottomRight,
}

impl ToastPosition {
    pub(crate) fn is_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopCenter | Self::TopRight)
    }

    pub(crate) fn is_left(self) -> bool {
        matches!(self, Self::TopLeft | Self::BottomLeft)
    }

    pub(crate) fn is_right(self) -> bool {
        matches!(self, Self::TopRight | Self::BottomRight)
    }
}
