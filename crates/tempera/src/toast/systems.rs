//! Toast appearance and layout.
//!
//! The behaviour (clock, expiry, ordering) is `tempera_widgets::toast`. Two
//! systems here dress it:
//!
//! - [`reconcile_toast_ui`] — gives every toast without a body its node tree
//!   (the toast entity *is* the card node, a child of the [`ToastStackRoot`]).
//! - [`tick_toasts`] — every frame: anchor the stack root at its corner, advance
//!   the slide spring, offset each toast by the measured height of the toasts
//!   newer than it, keep the message text and progress bar current.
//!
//! Nothing here despawns a toast. Expiry and dismissal are events (see the
//! behaviour crate); removing the toast entity removes its whole subtree.

use bevy::prelude::*;
use bevy::ui::ComputedNode;

use super::ToastConfig;
use super::components::{
    ToastMessageText, ToastProgressFill, ToastStackRoot, ToastStyled, ToastTitleText,
};
use crate::anim::Spring;
use crate::theme::{ColorPalette, FontHandle, Step, Tokens, Typography};
use tempera_widgets::toast::{
    Toast, ToastClose, ToastCreated, ToastDismissible, ToastDuration, ToastMessage,
    ToastShowProgress, ToastStack, ToastState, ToastTitle, ToastVariant,
};

/// The toast's own geometry, resolved from the spacing scale.
struct ToastMetrics {
    padding: f32,
    corner_radius: f32,
    spacing: f32,
    margin: f32,
    progress_height: f32,
}

impl ToastMetrics {
    fn from(tokens: &Tokens) -> Self {
        let at = |n: i8| tokens.scale.at(Step::new(n)).get();
        Self {
            padding: at(4),
            corner_radius: at(2),
            spacing: at(2),
            margin: at(4),
            progress_height: at(-2),
        }
    }
}

/// Assumed toast height for stacking before a toast has been laid out, in
/// logical pixels.
///
/// **Off the scale deliberately.** A toast is sized by its own content, and
/// this is only the figure used for the one frame before its `ComputedNode`
/// has a size.
const TOAST_HEIGHT: f32 = 70.0;

/// Slide-in feel: softer than the switch, so the toast glides rather than
/// snaps.
const SLIDE_K: f32 = 250.0;
const SLIDE_DAMPING: f32 = 25.0;

/// Slide offset in logical pixels at slide=0.0 (toast fully off-edge).
const SLIDE_OFFSET: f32 = 50.0;
/// Z-order so toasts paint above tooltips and menus.
const Z_TOAST: i32 = 3000;

/// Build the body of every toast that lacks one, parenting it to the stack
/// root (spawned on first need).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn reconcile_toast_ui(
    mut commands: Commands,
    palette: Res<ColorPalette>,
    typography: Res<Typography>,
    font: Res<FontHandle>,
    tokens: Res<Tokens>,
    config: Res<ToastConfig>,
    roots: Query<Entity, With<ToastStackRoot>>,
    toasts: Query<
        (
            Entity,
            &ToastVariant,
            &ToastMessage,
            Option<&ToastTitle>,
            &ToastState,
            Has<ToastShowProgress>,
            Has<ToastDismissible>,
        ),
        (With<Toast>, Without<ToastStyled>),
    >,
) {
    if toasts.is_empty() {
        return;
    }
    let metrics = ToastMetrics::from(&tokens);
    let stack_root = roots.iter().next().unwrap_or_else(|| {
        commands
            .spawn((
                ToastStackRoot,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(config.width),
                    height: Val::Px(0.0),
                    ..default()
                },
                GlobalZIndex(Z_TOAST),
                bevy::picking::Pickable::IGNORE,
                Name::new("tempera::toast::stack"),
            ))
            .id()
    });
    let label_font = font.text_font(typography.sm);
    let title_font = font.text_font(typography.base);

    for (toast, variant, message, title, state, show_progress, dismissible) in &toasts {
        let accent = variant_color(&palette, *variant);
        // A toast tracking work always gets a bar, asked for or not — it is
        // the only thing on screen saying the work is still going.
        let show_progress = state.holds_open() || show_progress;

        commands.entity(toast).insert((
            ToastStyled,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(config.width),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(metrics.padding)),
                border_radius: BorderRadius::all(Val::Px(metrics.corner_radius)),
                border: UiRect::all(Val::Px(1.0)),
                row_gap: Val::Px(metrics.spacing),
                ..default()
            },
            BackgroundColor(palette.popover),
            BorderColor::all(palette.border),
            // The card lets the pointer through; its close button does not.
            bevy::picking::Pickable::IGNORE,
            // Starts fully off-edge; the tick targets 1.0.
            Spring::<f32>::new(0.0),
            ChildOf(stack_root),
        ));

        let header = commands
            .spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(metrics.spacing),
                    align_items: AlignItems::Start,
                    ..default()
                },
                ChildOf(toast),
            ))
            .id();

        commands.spawn((
            Node {
                width: Val::Px(8.0),
                height: Val::Px(8.0),
                margin: UiRect::top(Val::Px(6.0)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(accent),
            ChildOf(header),
        ));

        let text_col = commands
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    flex_grow: 1.0,
                    ..default()
                },
                ChildOf(header),
            ))
            .id();

        if let Some(title) = title {
            commands.spawn((
                ToastTitleText,
                Text::new(title.0.clone()),
                title_font.clone(),
                TextColor(palette.foreground),
                ChildOf(text_col),
            ));
        }
        commands.spawn((
            ToastMessageText,
            Text::new(message.0.clone()),
            label_font.clone(),
            TextColor(palette.muted_foreground),
            ChildOf(text_col),
        ));

        if dismissible {
            commands
                .spawn((
                    ToastClose,
                    Node {
                        width: Val::Px(16.0),
                        height: Val::Px(16.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    crate::cursor::pointer(),
                    ChildOf(header),
                ))
                .with_child((
                    Text::new("×"),
                    label_font.clone(),
                    TextColor(palette.muted_foreground),
                    bevy::picking::Pickable::IGNORE,
                ));
        }

        if show_progress {
            let track = commands
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(metrics.progress_height),
                        border_radius: BorderRadius::all(Val::Px(metrics.progress_height * 0.5)),
                        ..default()
                    },
                    BackgroundColor(palette.muted),
                    ChildOf(toast),
                ))
                .id();
            commands.spawn((
                ToastProgressFill,
                Node {
                    width: Val::Percent(0.0),
                    height: Val::Percent(100.0),
                    border_radius: BorderRadius::all(Val::Px(metrics.progress_height * 0.5)),
                    ..default()
                },
                BackgroundColor(accent),
                ChildOf(track),
            ));
        }
    }
}

/// Drive every styled toast each frame. Every write compares first: a settled
/// stack dirties no `Node` and so costs no layout.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn tick_toasts(
    time: Res<Time>,
    tokens: Res<Tokens>,
    config: Res<ToastConfig>,
    stack: Res<ToastStack>,
    mut roots: Query<&mut Node, (With<ToastStackRoot>, Without<Toast>)>,
    mut toasts: Query<(Entity, &mut Spring<f32>, &mut Node), (With<Toast>, With<ToastStyled>)>,
    sizes: Query<&ComputedNode, With<Toast>>,
    data: Query<(Option<&ToastCreated>, &ToastDuration, &ToastState), With<Toast>>,
    changed_messages: Query<(), Changed<ToastMessage>>,
    messages: Query<&ToastMessage>,
    parents: Query<&ChildOf>,
    mut message_texts: Query<(Entity, &mut Text), With<ToastMessageText>>,
    mut fills: Query<
        (Entity, &mut Node),
        (
            With<ToastProgressFill>,
            Without<Toast>,
            Without<ToastStackRoot>,
        ),
    >,
) {
    let metrics = ToastMetrics::from(&tokens);
    let now = time.elapsed_secs();
    let dt = time.delta_secs();
    let position = config.position;

    // 1. Anchor the stack root at its corner.
    for mut node in &mut roots {
        let margin = Val::Px(metrics.margin);
        let (left, right) = match position {
            p if p.is_left() => (margin, Val::Auto),
            p if p.is_right() => (Val::Auto, margin),
            _ => (Val::Percent(50.0), Val::Auto),
        };
        let (top, bottom) = if position.is_top() {
            (margin, Val::Auto)
        } else {
            (Val::Auto, margin)
        };
        let centre_shift = if left == Val::Percent(50.0) {
            Val::Px(-config.width * 0.5)
        } else {
            Val::Px(0.0)
        };
        let width = Val::Px(config.width);
        if node.left != left
            || node.right != right
            || node.top != top
            || node.bottom != bottom
            || node.width != width
            || node.margin.left != centre_shift
        {
            node.left = left;
            node.right = right;
            node.top = top;
            node.bottom = bottom;
            node.width = width;
            node.margin.left = centre_shift;
        }
    }

    // 2. Message text, in place, for any toast whose message changed.
    if !changed_messages.is_empty() {
        for (entity, mut text) in &mut message_texts {
            let Some(message) = parents
                .iter_ancestors(entity)
                .find_map(|a| messages.get(a).ok())
            else {
                continue;
            };
            if text.0 != message.0 {
                text.0 = message.0.clone();
            }
        }
    }

    // 3. Slide and stack every toast. A toast's offset is the measured height
    //    of each toast newer than it, plus the gap; one not laid out yet counts
    //    as `TOAST_HEIGHT`.
    for (entity, mut slide, mut node) in &mut toasts {
        slide.target = 1.0;
        slide.step(dt, SLIDE_K, SLIDE_DAMPING);
        let slide_t = slide.value.clamp(0.0, 1.0);

        let offset: f32 = stack
            .newer_than(entity)
            .map(|newer| {
                let measured = sizes
                    .get(newer)
                    .map_or(0.0, |c| c.size().y * c.inverse_scale_factor());
                let height = if measured > 0.0 {
                    measured
                } else {
                    TOAST_HEIGHT
                };
                height + metrics.spacing
            })
            .sum();
        let slide_in = SLIDE_OFFSET * (1.0 - slide_t);

        let (left, right) = match position {
            p if p.is_left() => (Val::Px(-slide_in), Val::Auto),
            p if p.is_right() => (Val::Auto, Val::Px(-slide_in)),
            _ => (Val::Px(0.0), Val::Auto),
        };
        let (top, bottom) = if position.is_top() {
            (Val::Px(offset), Val::Auto)
        } else {
            (Val::Auto, Val::Px(offset))
        };
        let width = Val::Px(config.width);
        if node.left != left
            || node.right != right
            || node.top != top
            || node.bottom != bottom
            || node.width != width
        {
            node.left = left;
            node.right = right;
            node.top = top;
            node.bottom = bottom;
            node.width = width;
        }
    }

    // 4. Progress-bar fills.
    for (entity, mut node) in &mut fills {
        let Some((created, duration, state)) = parents
            .iter_ancestors(entity)
            .find_map(|a| data.get(a).ok())
        else {
            continue;
        };
        // A tracked fraction wins; otherwise the bar is the countdown.
        // Indeterminate work holds the toast open, so a countdown would be a
        // lie: show a full bar rather than an empty one that never moves.
        let p = match (state.progress(), state.holds_open()) {
            (Some(fraction), _) => fraction.clamp(0.0, 1.0),
            (None, true) => 1.0,
            (None, false) => {
                let dur = duration.0.as_secs_f32();
                match created {
                    _ if dur <= 0.0 => 1.0,
                    Some(c) => ((now - c.0) / dur).clamp(0.0, 1.0),
                    None => 0.0,
                }
            }
        };
        let width = Val::Percent(p * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
}

#[inline]
fn variant_color(palette: &ColorPalette, variant: ToastVariant) -> Color {
    match variant {
        ToastVariant::Default => palette.foreground,
        ToastVariant::Destructive => palette.destructive,
    }
}
