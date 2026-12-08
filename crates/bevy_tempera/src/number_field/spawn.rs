use bevy::ecs::system::SystemParam;
use bevy::picking::events::{PointerClick, PointerOut, PointerOver};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;

use super::components::NumberFieldConfig;
use crate::button::{ButtonContent, ButtonSize, ButtonStyle, ButtonVariant, spawn_button};
use crate::text_input::{TextInputStyle, spawn_text_input};
use crate::theme::{ControlSize, Spacing, Step, StyledNode};
use bevy_tempera_widgets::number_field::{
    NumberField, NumberFieldInput, NumberFieldKind, NumberFieldRange, NumberFieldStep,
    NumberFieldValue,
};

/// The theme slices [`spawn_number_field`] reads.
#[derive(SystemParam)]
pub struct NumberFieldStyle<'w> {
    /// Style of the value input.
    pub text_input: TextInputStyle<'w>,
    /// Style of the stepper buttons.
    pub button: ButtonStyle<'w>,
    /// The spacing scale.
    pub spacing: Res<'w, Spacing>,
}

/// Spawn a number field with default styling. Returns the root entity.
/// Observe `ValueChange<f32>` on it to react to changes, and write
/// [`NumberFieldValue`] in response (or add `number_field_self_update`).
pub fn spawn_number_field(
    commands: &mut Commands,
    style: &NumberFieldStyle,
    initial: f32,
    range: NumberFieldRange,
    step: f32,
) -> Entity {
    let initial = initial.clamp(range.min, range.max);

    let root = commands
        .spawn((
            NumberField,
            NumberFieldValue(initial),
            range,
            NumberFieldStep(step),
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(style.spacing.xxs),
                align_items: AlignItems::Center,
                ..default()
            },
            Name::new("bevy_tempera::number_field"),
        ))
        .id();

    // Decrement button.
    let dec = spawn_button(
        commands,
        &style.button,
        ButtonContent::text("−"),
        ButtonVariant::Outline,
    );
    commands
        .entity(dec)
        .insert(ButtonSize::Sm)
        .insert(NumberFieldKind::Decrement)
        .insert(ChildOf(root));

    let handle = spawn_text_input(commands, &style.text_input, format!("{initial}"), "0");
    commands.entity(handle.inner).insert(NumberFieldInput);
    // Overriding the text input's own declaration, not adding to it: a
    // number field is narrower and shorter than a bare input, so it
    // re-declares the two theme-derived values it wants different and lets
    // the rest stand. Writing a whole `Node` here — as this used to — also
    // clobbered the input's structural fields, and the width was a bare 80.
    commands.entity(handle.surround).insert((
        StyledNode::new()
            .height(ControlSize::Sm)
            .padding_x(Step::new(2))
            .radius(Step::new(1)),
        Node {
            // A content measure: how wide a numeric field needs to be for
            // the digits it holds. No scale predicts that.
            width: Val::Px(80.0),
            border: UiRect::all(Val::Px(1.0)),
            align_items: AlignItems::Center,
            ..default()
        },
        ChildOf(root),
    ));

    // Increment button.
    let inc = spawn_button(
        commands,
        &style.button,
        ButtonContent::text("+"),
        ButtonVariant::Outline,
    );
    commands
        .entity(inc)
        .insert(ButtonSize::Sm)
        .insert(NumberFieldKind::Increment)
        .insert(ChildOf(root));

    root
}

/// Spawn a number field with caller-specified dimensions and colors.
/// The `[−] [value] [+]` segments share the same background and
/// height, forming a connected strip (Plasticity-style).
///
/// Steppers are plain entities (not `TemperaButton`) so the button
/// repaint system doesn't override the configured background.
pub fn spawn_number_field_with(
    commands: &mut Commands,
    style: &NumberFieldStyle,
    initial: f32,
    range: NumberFieldRange,
    step: f32,
    config: NumberFieldConfig,
) -> Entity {
    use bevy::ui_widgets::Activate;

    let initial = initial.clamp(range.min, range.max);

    let root = commands
        .spawn((
            NumberField,
            NumberFieldValue(initial),
            range,
            NumberFieldStep(step),
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(config.gap),
                align_items: AlignItems::Center,
                ..default()
            },
            Name::new("bevy_tempera::number_field"),
        ))
        .id();

    let stepper_text_font = style
        .text_input
        .font
        .text_font(style.text_input.typography.xs);
    let stepper_text_color = TextColor(style.button.palette.muted_foreground);
    let bg = config.bg;
    let bg_hover = config.bg_hover;

    // Decrement — left end-cap.
    let dec = commands
        .spawn((
            NumberFieldKind::Decrement,
            Node {
                width: Val::Px(config.stepper_width),
                height: Val::Px(config.height),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius {
                    top_left: CornerRadius::all(Val::Px(config.border_radius)),
                    bottom_left: CornerRadius::all(Val::Px(config.border_radius)),
                    top_right: CornerRadius::ZERO,
                    bottom_right: CornerRadius::ZERO,
                },
                ..default()
            },
            BackgroundColor(bg),
            Hovered::default(),
            crate::cursor::pointer(),
            ChildOf(root),
        ))
        .id();
    commands.spawn((
        Text::new("−"),
        stepper_text_font.clone(),
        stepper_text_color,
        bevy::picking::Pickable::IGNORE,
        ChildOf(dec),
    ));
    commands
        .entity(dec)
        .observe(move |_: On<PointerClick>, mut commands: Commands| {
            commands.trigger(Activate { entity: dec });
        });
    commands.entity(dec).observe(
        move |mut on: On<PointerOver>, mut bg_q: Query<&mut BackgroundColor>| {
            if let Ok(mut b) = bg_q.get_mut(dec) {
                b.0 = bg_hover;
            }
            on.propagate(false);
        },
    );
    commands.entity(dec).observe(
        move |mut on: On<PointerOut>, mut bg_q: Query<&mut BackgroundColor>| {
            if let Ok(mut b) = bg_q.get_mut(dec) {
                b.0 = bg;
            }
            on.propagate(false);
        },
    );

    // Text input — no individual rounding, shared background, centered text.
    let handle = spawn_text_input(commands, &style.text_input, format!("{initial}"), "0");
    commands.entity(handle.inner).insert((
        NumberFieldInput,
        TextLayout::no_wrap().with_justify(bevy::text::Justify::Center),
    ));
    commands.entity(handle.surround).insert((
        Node {
            width: Val::Px(config.input_width),
            height: Val::Px(config.height),
            border: UiRect::ZERO,
            border_radius: BorderRadius::ZERO,
            padding: UiRect::horizontal(Val::Px(4.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(config.input_bg),
        BorderColor::all(Color::NONE),
        ChildOf(root),
    ));

    // Increment — right end-cap.
    let inc = commands
        .spawn((
            NumberFieldKind::Increment,
            Node {
                width: Val::Px(config.stepper_width),
                height: Val::Px(config.height),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius {
                    top_left: CornerRadius::ZERO,
                    bottom_left: CornerRadius::ZERO,
                    top_right: CornerRadius::all(Val::Px(config.border_radius)),
                    bottom_right: CornerRadius::all(Val::Px(config.border_radius)),
                },
                ..default()
            },
            BackgroundColor(bg),
            Hovered::default(),
            crate::cursor::pointer(),
            ChildOf(root),
        ))
        .id();
    commands.spawn((
        Text::new("+"),
        stepper_text_font,
        stepper_text_color,
        bevy::picking::Pickable::IGNORE,
        ChildOf(inc),
    ));
    commands
        .entity(inc)
        .observe(move |_: On<PointerClick>, mut commands: Commands| {
            commands.trigger(Activate { entity: inc });
        });
    commands.entity(inc).observe(
        move |mut on: On<PointerOver>, mut bg_q: Query<&mut BackgroundColor>| {
            if let Ok(mut b) = bg_q.get_mut(inc) {
                b.0 = bg_hover;
            }
            on.propagate(false);
        },
    );
    commands.entity(inc).observe(
        move |mut on: On<PointerOut>, mut bg_q: Query<&mut BackgroundColor>| {
            if let Ok(mut b) = bg_q.get_mut(inc) {
                b.0 = bg;
            }
            on.propagate(false);
        },
    );

    root
}
