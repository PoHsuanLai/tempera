use core::time::Duration;

use bevy::ecs::system::SystemParam;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::{EditableText, TextCursorStyle};
use bevy_resvg::prelude::{SvgAsset, SvgColor, UiSvg};

use super::components::{TextInput, TextInputPlaceholder, TextInputVariant};
use crate::theme::{
    ColorPalette, ControlSize, FontHandle, Metrics, Spacing, Step, StyledNode, ThemeTextColor,
    Typography, tokens,
};

/// The height an input used to declare for itself, kept as a reference
/// value.
///
/// **Nothing lays out from this any more** — the live height comes from
/// [`ControlSize::Md`], because an input is a control and its height is
/// declared once for all controls rather than here.
///
/// It survives as the fixed point in
/// `an_input_is_as_tall_as_the_declared_control`: if a future edit to
/// `Density`'s multiplier table moves `control_md` off 32, that test fails
/// and someone decides deliberately, rather than the input quietly
/// desynchronising from the buttons beside it. Deleting it would delete
/// that check.
#[cfg(test)]
pub(crate) const HEIGHT: f32 = 32.0;

/// A **content measure**, not a grid value.
///
/// 240px is how wide a single-line input wants to be for the text people
/// type into it. No spacing scale predicts that, and snapping it to one
/// would be false precision — see [`Metrics::measure`].
pub(crate) const DEFAULT_WIDTH: f32 = 240.0;

/// The theme slices [`spawn_text_input`] reads.
#[derive(SystemParam)]
pub struct TextInputStyle<'w> {
    /// The colour palette.
    pub palette: Res<'w, ColorPalette>,
    /// The spacing scale.
    pub spacing: Res<'w, Spacing>,
    /// The type ramp.
    pub typography: Res<'w, Typography>,
    /// The font handles.
    pub font: Res<'w, FontHandle>,
    /// The geometry half — see [`Metrics`].
    pub metrics: Metrics<'w>,
}

/// Returned from [`spawn_text_input`] — the two entities that make up
/// the widget.
#[derive(Clone, Copy, Debug)]
pub struct TextInputHandle {
    /// Tempera-styled root carrying the [`TextInput`] marker, border,
    /// background, and flex layout that vertically centers the inner.
    /// Parent this into your layout.
    pub surround: Entity,
    /// The [`bevy::ui_widgets::TextInput`]-owning inner Node.
    /// [`EditableText`], [`EditableTextFilter`](bevy::text::EditableTextFilter),
    /// and [`TabIndex`] all live here. Use this when you need to attach
    /// Bevy text components or focus the entity manually.
    pub inner: Entity,
}

impl TextInputHandle {
    /// Surround entity, for the common case where the caller just
    /// needs something to parent into their layout.
    #[inline]
    pub fn id(self) -> Entity {
        self.surround
    }
}

impl From<TextInputHandle> for Entity {
    fn from(h: TextInputHandle) -> Self {
        h.surround
    }
}

/// Spawn a styled single-line text input.
///
/// Layout is two entities: a **surround** that owns the border /
/// background / padding and centers the inner Node vertically via
/// flex, and an **inner** that owns the `TextInputNode`. cosmic-text
/// always anchors text to the top of its Node, so the inner is sized
/// to the line-height and the surround handles vertical centering.
///
/// Picking observers from `bevy_ui_text_input` (focus on click, drag,
/// multi-click selection, keyboard input dispatch) are attached
/// directly to the `TextInputNode` entity. Picking dispatches to the
/// topmost UI node under the cursor — the inner is rendered on top of
/// the surround (children render above parents in `bevy_ui`), so the
/// click reaches the inner's observers.
pub fn spawn_text_input(
    commands: &mut Commands,
    style: &TextInputStyle,
    initial: impl Into<String>,
    placeholder: impl Into<String>,
) -> TextInputHandle {
    spawn_text_input_inner(
        commands,
        style,
        initial,
        placeholder,
        None,
        TextInputVariant::default(),
    )
}

/// What [`spawn_text_input_with`] varies: the look and an optional leading icon.
#[derive(Clone, Debug, Default)]
pub struct TextInputSpec {
    /// Outline or filled; [`TextInputVariant::Outline`] is the default.
    pub variant: TextInputVariant,
    /// A leading icon drawn inside the surround.
    pub icon: Option<Handle<SvgAsset>>,
}

/// Spawn a styled input with a [`TextInputSpec`].
pub fn spawn_text_input_with(
    commands: &mut Commands,
    style: &TextInputStyle,
    initial: impl Into<String>,
    placeholder: impl Into<String>,
    spec: TextInputSpec,
) -> TextInputHandle {
    spawn_text_input_inner(
        commands,
        style,
        initial,
        placeholder,
        spec.icon,
        spec.variant,
    )
}

/// The leading icon's box.
///
/// Half the control's height, which is the same rule `spawn_button` applies to
/// a text-bearing button's icon (`height * 0.5`) and the same 16 the command
/// palette uses in an identical row. It was 14, which put the vertical gutter
/// at 9 — off the scale, and inconsistent with both neighbours.
const ICON_SIZE: f32 = 16.0;

fn spawn_text_input_inner(
    commands: &mut Commands,
    style: &TextInputStyle,
    initial: impl Into<String>,
    placeholder: impl Into<String>,
    icon: Option<Handle<SvgAsset>>,
    variant: TextInputVariant,
) -> TextInputHandle {
    let initial = initial.into();
    let placeholder = placeholder.into();

    let text_font = style.font.text_font(style.typography.sm);
    let line_height = style.typography.sm * 1.2;

    let has_icon = icon.is_some();
    let surround = commands
        .spawn((
            TextInput,
            variant,
            StyledNode::new()
                .height(ControlSize::Md)
                .radius(Step::new(1)),
            Node {
                width: Val::Px(DEFAULT_WIDTH),
                // Reserved on *every* variant, not just `Outline`. A
                // `bevy_ui` border is drawn inside the box, so growing one
                // from 0 to 1px on focus would reflow the text the user is
                // typing. The width is always here; `systems` paints it
                // `Color::NONE` when the variant has no resting edge.
                border: UiRect::all(Val::Px(1.0)),
                padding: UiRect::horizontal(Val::Px(10.0)),
                align_items: AlignItems::Center,
                column_gap: if has_icon {
                    Val::Px(style.spacing.sm)
                } else {
                    Val::ZERO
                },
                ..default()
            },
            BackgroundColor(style.palette.background),
            BorderColor::all(style.palette.input),
            Hovered::default(),
            crate::cursor::text(),
            Name::new("bevy_tempera::text_input"),
        ))
        .id();

    if let Some(icon) = icon {
        commands.spawn((
            UiSvg(icon),
            SvgColor(style.palette.muted_foreground),
            Node {
                width: Val::Px(ICON_SIZE),
                height: Val::Px(ICON_SIZE),
                flex_shrink: 0.0,
                ..default()
            },
            bevy::picking::Pickable::IGNORE,
            ChildOf(surround),
        ));
    }

    let is_empty = initial.is_empty();
    let mut editable = if is_empty {
        EditableText::default()
    } else {
        EditableText::new(&initial)
    };
    editable.cursor_blink_period = Duration::from_secs_f32(0.55);

    let accent = style.palette.accent.to_srgba();
    let inner_id = commands
        .spawn((
            bevy::ui_widgets::TextInput,
            editable,
            TextLayout::no_wrap(),
            text_font.clone(),
            ThemeTextColor(tokens::FOREGROUND),
            TextCursorStyle {
                color: style.palette.foreground,
                selection_color: style.palette.accent,
                unfocused_selection_color: Color::srgba(
                    accent.red,
                    accent.green,
                    accent.blue,
                    accent.alpha * 0.4,
                ),
                selected_text_color: Some(style.palette.accent_foreground),
                selection_radius: 0.0,
            },
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(line_height),
                ..default()
            },
            // Stop the click-to-focus traversal here. Without TabIndex,
            // `bevy_input_focus` walks past the text input to the Window.
            TabIndex(0),
            ChildOf(surround),
            Name::new("bevy_tempera::text_input::inner"),
        ))
        .id();

    if !placeholder.is_empty() {
        commands.spawn((
            TextInputPlaceholder,
            Text::new(placeholder),
            text_font,
            TextColor(style.palette.muted_foreground),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                display: if is_empty {
                    Display::Flex
                } else {
                    Display::None
                },
                ..default()
            },
            bevy::picking::Pickable::IGNORE,
            ChildOf(inner_id),
        ));
    }

    TextInputHandle {
        surround,
        inner: inner_id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeConfig;

    #[test]
    fn an_input_is_as_tall_as_the_declared_control() {
        // A text input, a default button and a select sit next to each
        // other in every form tempera renders. If their heights drift they
        // stop sharing a baseline — the exact defect that made the settings
        // dialog and the command palette look *almost* aligned. Each was
        // tuned separately; this is the assertion that says they are the
        // same quantity.
        let tokens = ThemeConfig::default().build().unwrap();
        assert_eq!(tokens.sizing.get(ControlSize::Md).get(), HEIGHT);
        assert_eq!(crate::button::ButtonSize::Md.height(), HEIGHT);
    }

    #[test]
    fn the_default_width_is_a_content_measure_and_stays_put() {
        // Deliberately *not* on the scale, and deliberately not moved by a
        // base change: how wide an input wants to be is a fact about the
        // text people type into it. Pinned so that a later sweep does not
        // "tidy" it onto the grid.
        assert_eq!(DEFAULT_WIDTH, 240.0);
    }
}
