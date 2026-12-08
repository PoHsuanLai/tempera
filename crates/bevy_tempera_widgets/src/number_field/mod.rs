//! Number field behaviour: a numeric value with a range, a step, a text buffer
//! and two steppers.
//!
//! The styled layer spawns a [`NumberField`] root carrying
//! [`NumberFieldValue`], [`NumberFieldRange`] and [`NumberFieldStep`] (and,
//! optionally, [`NumberFieldPrecision`]), two stepper buttons tagged
//! [`NumberFieldKind`], and a text entity tagged [`NumberFieldInput`] (an
//! `EditableText`). This module is what they do.
//!
//! ## Widgets propose, the app decides
//!
//! The field never writes [`NumberFieldValue`] on user input. A stepper
//! activation emits `ValueChange<f32>` with `is_final = true`; typing emits one
//! with `is_final = false` for each edit that parses to a new value, then a
//! final one when the edit is committed with Enter or when the text loses
//! focus. Every proposed value is already clamped to [`NumberFieldRange`].
//!
//! The text buffer shows what was typed, but the committed value changes only
//! when the app writes it — or opts in to [`number_field_self_update`]. On
//! commit, and whenever the buffer holds something no number can grow into
//! (see [`is_partial_number`]), the buffer is rolled back to the committed
//! value's text.
//!
//! The text entity admits only the characters of [`number_char`].
//!
//! ## Accessibility
//!
//! The root is a `SpinButton` with the value, minimum, maximum (when finite)
//! and step.
//!
//! Known gap: blur is detected from `InputFocus` changes, so a field removed
//! from the world while focused never commits.

use accesskit::{Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusedInput, InputFocus};
use bevy::prelude::*;
use bevy::reflect::Reflect;
use bevy::text::{EditableText, EditableTextFilter, TextEdit};
use bevy::ui_widgets::{Activate, ValueChange};

#[cfg(test)]
mod tests;

/// The number field root.
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
#[require(
    NumberFieldValue,
    NumberFieldRange,
    NumberFieldStep,
    AccessibilityNode(AccessNode::new(Role::SpinButton))
)]
pub struct NumberField;

/// The committed value. Written by the app in response to the field's
/// `ValueChange<f32>` (or by the opt-in [`number_field_self_update`]).
#[derive(Component, Reflect, Clone, Copy, Debug, Default)]
#[reflect(Component, Default)]
pub struct NumberFieldValue(pub f32);

/// Min/max clamps.
#[derive(Component, Reflect, Clone, Copy, Debug)]
#[reflect(Component, Default)]
#[component(immutable)]
pub struct NumberFieldRange {
    /// Smallest allowed value.
    pub min: f32,
    /// Largest allowed value.
    pub max: f32,
}

impl Default for NumberFieldRange {
    fn default() -> Self {
        Self {
            min: f32::NEG_INFINITY,
            max: f32::INFINITY,
        }
    }
}

/// How much a stepper moves the value.
#[derive(Component, Reflect, Clone, Copy, Debug)]
#[reflect(Component, Default)]
#[component(immutable)]
pub struct NumberFieldStep(pub f32);

impl Default for NumberFieldStep {
    fn default() -> Self {
        Self(1.0)
    }
}

/// Display precision (decimal digits). When absent, Rust's default float
/// formatting is used.
#[derive(Component, Reflect, Clone, Copy, Debug, Default)]
#[reflect(Component, Default)]
#[component(immutable)]
pub struct NumberFieldPrecision(pub usize);

/// Tag on the two stepper buttons (direct children of the [`NumberField`]).
#[derive(Component, Reflect, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[reflect(Component, Default)]
pub enum NumberFieldKind {
    /// The `+` button.
    #[default]
    Increment,
    /// The `-` button.
    Decrement,
}

/// Tag on the text entity (the one with `EditableText`) of a field. It is a
/// descendant of the [`NumberField`] it edits, found through the hierarchy.
/// Adds the per-character filter.
#[derive(Component, Reflect, Clone, Copy, Debug, Default)]
#[reflect(Component, Default)]
pub struct NumberFieldInput;

/// On a [`NumberFieldInput`] whose edit was just committed: the buffer is put
/// back to the committed value's text, then the marker removed.
#[derive(Component, Reflect, Clone, Copy, Debug, Default)]
#[reflect(Component, Default)]
pub struct NumberFieldRollback;

/// On a [`NumberFieldInput`] the user has typed into since its last commit.
///
/// Comparing the buffer with the committed value's text is not enough to tell
/// "edited" from "not": with self-update on, typing `7` makes the committed
/// value `7`, so the buffer matches it and Enter would have nothing to say
/// although the edit was never reported as final. Set when the buffer first
/// differs from the committed text, cleared by the commit.
#[derive(Component, Reflect, Clone, Copy, Debug, Default)]
#[reflect(Component, Default)]
pub struct NumberFieldEdited;

/// Registers the number field behaviour.
#[derive(Default)]
pub struct NumberFieldBehaviorPlugin;

impl Plugin for NumberFieldBehaviorPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<NumberField>()
            .register_type::<NumberFieldValue>()
            .register_type::<NumberFieldRange>()
            .register_type::<NumberFieldStep>()
            .register_type::<NumberFieldPrecision>()
            .register_type::<NumberFieldKind>()
            .register_type::<NumberFieldInput>()
            .register_type::<NumberFieldRollback>()
            .register_type::<NumberFieldEdited>()
            .add_observer(filter_input)
            .add_observer(stepper_on_activate)
            .add_observer(commit_on_enter)
            .add_systems(
                Update,
                (
                    sync_accessibility,
                    sync_buffer_from_value,
                    reject_invalid_buffer,
                    propose_from_buffer,
                    commit_on_blur,
                    rollback_buffer,
                )
                    .chain(),
            );
    }
}

/// Per-character gate for a number field's text buffer. Bevy's
/// `EditableTextFilter` only sees single characters, so this is just the
/// alphabet; [`is_partial_number`] judges the whole string.
pub fn number_char(c: char) -> bool {
    c.is_ascii_digit() || c == '.' || c == '-'
}

/// Whether `s` is a number, or a state on the way to one: `""`, `"-"`, `"1."`,
/// `"-.5"`. Rejects `"1.2.3"`, `"--5"` and `"5-"`.
pub fn is_partial_number(s: &str) -> bool {
    let body = s.strip_prefix('-').unwrap_or(s);
    let mut dots = 0;
    body.chars().all(|c| match c {
        '.' => {
            dots += 1;
            dots == 1
        }
        c => c.is_ascii_digit(),
    })
}

/// The text a committed `value` shows in the buffer.
pub fn format_value(value: f32, precision: Option<&NumberFieldPrecision>) -> String {
    match precision {
        Some(p) => format!("{:.prec$}", value, prec = p.0),
        None => format!("{value}"),
    }
}

/// The [`NumberField`] a [`NumberFieldInput`] belongs to: its nearest ancestor
/// that is one.
fn field_of(
    input: Entity,
    parents: &Query<&ChildOf>,
    fields: &Query<(), With<NumberField>>,
) -> Option<Entity> {
    parents.iter_ancestors(input).find(|e| fields.contains(*e))
}

fn filter_input(on: On<Add<NumberFieldInput>>, mut commands: Commands) {
    commands
        .entity(on.entity)
        .insert(EditableTextFilter::new(number_char));
}

/// On `Activate` of a stepper, propose the parent field's value ±step, clamped
/// to range, as a final `ValueChange<f32>`. Does not write
/// [`NumberFieldValue`]; at a range edge, where the clamped value equals the
/// current one, nothing is proposed.
fn stepper_on_activate(
    on: On<Activate>,
    steppers: Query<(&NumberFieldKind, &ChildOf)>,
    fields: Query<(&NumberFieldValue, &NumberFieldRange, &NumberFieldStep), With<NumberField>>,
    mut commands: Commands,
) {
    let Ok((kind, parent)) = steppers.get(on.entity) else {
        return;
    };
    let Ok((value, range, step)) = fields.get(parent.0) else {
        return;
    };
    let delta = match kind {
        NumberFieldKind::Increment => step.0,
        NumberFieldKind::Decrement => -step.0,
    };
    let new_value = (value.0 + delta).clamp(range.min, range.max);
    if (new_value - value.0).abs() > f32::EPSILON {
        commands.trigger(ValueChange {
            source: parent.0,
            value: new_value,
            is_final: true,
        });
    }
}

/// Opt-in observer: apply a `ValueChange<f32>` proposed by a number field to
/// its [`NumberFieldValue`], clamped to the field's range.
///
/// Not registered by tempera on its own. Add it with
/// `app.add_observer(number_field_self_update)` or through
/// `TemperaSelfUpdatePlugin`. Without it (or an observer of your own that
/// writes `NumberFieldValue`) the field never changes.
pub fn number_field_self_update(
    on: On<ValueChange<f32>>,
    mut fields: Query<(&mut NumberFieldValue, &NumberFieldRange), With<NumberField>>,
) {
    let Ok((mut value, range)) = fields.get_mut(on.source) else {
        return;
    };
    let new_value = on.value.clamp(range.min, range.max);
    if value.0 != new_value {
        value.0 = new_value;
    }
}

/// The spin button's accessible value, bounds and step follow the field.
fn sync_accessibility(
    mut fields: Query<
        (
            &NumberFieldValue,
            &NumberFieldRange,
            &NumberFieldStep,
            &mut AccessibilityNode,
        ),
        With<NumberField>,
    >,
) {
    for (value, range, step, mut node) in &mut fields {
        let (v, step) = (f64::from(value.0), f64::from(step.0));
        if node.0.numeric_value() != Some(v) {
            node.0.set_numeric_value(v);
        }
        if node.0.numeric_value_step() != Some(step) {
            node.0.set_numeric_value_step(step);
        }
        let min = range.min.is_finite().then(|| f64::from(range.min));
        if node.0.min_numeric_value() != min {
            match min {
                Some(m) => node.0.set_min_numeric_value(m),
                None => node.0.clear_min_numeric_value(),
            }
        }
        let max = range.max.is_finite().then(|| f64::from(range.max));
        if node.0.max_numeric_value() != max {
            match max {
                Some(m) => node.0.set_max_numeric_value(m),
                None => node.0.clear_max_numeric_value(),
            }
        }
    }
}

fn set_buffer(editable: &mut EditableText, text: &str) {
    if editable.value().chars().eq(text.chars()) {
        return;
    }
    editable.editor_mut().set_text(text);
    editable.queue_edit(TextEdit::TextEnd(false));
}

/// Mirror [`NumberFieldValue`] into the text buffer so the field shows the
/// current number. Runs when the value is mutated.
fn sync_buffer_from_value(
    values: Query<(Ref<NumberFieldValue>, Option<&NumberFieldPrecision>), With<NumberField>>,
    marker: Query<(), With<NumberField>>,
    parents: Query<&ChildOf>,
    mut inputs: Query<(Entity, &mut EditableText), With<NumberFieldInput>>,
) {
    for (input, mut editable) in &mut inputs {
        let Some(field) = field_of(input, &parents, &marker) else {
            continue;
        };
        let Ok((value, precision)) = values.get(field) else {
            continue;
        };
        if value.is_changed() {
            set_buffer(&mut editable, &format_value(value.0, precision));
        }
    }
}

/// Undo an edit that left the buffer in a state no number can grow out of
/// (`1.2.3`, `--5`, `5-`, a pasted `1-2`), by restoring the committed value's
/// text.
fn reject_invalid_buffer(
    mut inputs: Query<(Entity, &mut EditableText), (With<NumberFieldInput>, Changed<EditableText>)>,
    marker: Query<(), With<NumberField>>,
    parents: Query<&ChildOf>,
    fields: Query<(&NumberFieldValue, Option<&NumberFieldPrecision>), With<NumberField>>,
) {
    for (input, mut editable) in &mut inputs {
        if is_partial_number(editable.value().to_string().trim()) {
            continue;
        }
        let Some(field) = field_of(input, &parents, &marker) else {
            continue;
        };
        let Ok((value, precision)) = fields.get(field) else {
            continue;
        };
        let restored = format_value(value.0, precision);
        editable.editor_mut().set_text(&restored);
        editable.queue_edit(TextEdit::TextEnd(false));
    }
}

/// While the user types, propose the parsed, range-clamped buffer as a
/// non-final `ValueChange<f32>`.
///
/// This never writes [`NumberFieldValue`]. A buffer that merely shows the
/// committed value (including one the precision rounded) proposes nothing, so
/// a value set by the app does not echo back as a change.
fn propose_from_buffer(
    inputs: Query<(Entity, &EditableText), (With<NumberFieldInput>, Changed<EditableText>)>,
    marker: Query<(), With<NumberField>>,
    parents: Query<&ChildOf>,
    fields: Query<
        (
            &NumberFieldValue,
            &NumberFieldRange,
            Option<&NumberFieldPrecision>,
        ),
        With<NumberField>,
    >,
    mut commands: Commands,
) {
    for (input, editable) in &inputs {
        let Some(field) = field_of(input, &parents, &marker) else {
            continue;
        };
        let Ok((value, range, precision)) = fields.get(field) else {
            continue;
        };
        let text_owned = editable.value().to_string();
        let text = text_owned.trim();
        if text == format_value(value.0, precision) {
            continue;
        }
        commands.entity(input).insert(NumberFieldEdited);
        let Ok(parsed) = text.parse::<f32>() else {
            continue;
        };
        let clamped = parsed.clamp(range.min, range.max);
        if (clamped - value.0).abs() > f32::EPSILON {
            commands.trigger(ValueChange {
                source: field,
                value: clamped,
                is_final: false,
            });
        }
    }
}

/// Finish an edit of the field behind `input`: propose the parsed buffer as a
/// final `ValueChange<f32>` when it parses, then mark the input for rollback.
///
/// The rollback ([`rollback_buffer`], which runs after the proposal's observers
/// have) puts the committed value's text back, whether the buffer was
/// unparseable, or the app declined (or never applied) the proposal: the field
/// ends up showing what [`NumberFieldValue`] actually holds.
///
/// An input that was never edited commits nothing: focusing and blurring, or
/// Enter followed by the blur it causes, must not each report a "final" value.
fn commit(
    input: Entity,
    editable: &EditableText,
    edited: bool,
    field: Entity,
    (value, range, precision): (f32, NumberFieldRange, Option<&NumberFieldPrecision>),
    commands: &mut Commands,
) {
    let text = editable.value().to_string();
    if !edited && text.trim() == format_value(value, precision) {
        return;
    }
    commands.entity(input).remove::<NumberFieldEdited>();
    if let Ok(parsed) = text.trim().parse::<f32>() {
        commands.trigger(ValueChange {
            source: field,
            value: parsed.clamp(range.min, range.max),
            is_final: true,
        });
    }
    commands.entity(input).insert(NumberFieldRollback);
}

/// Enter in a number field's text commits the edit (see [`commit`]).
fn commit_on_enter(
    on: On<FocusedInput<KeyboardInput>>,
    inputs: Query<(&EditableText, Has<NumberFieldEdited>), With<NumberFieldInput>>,
    marker: Query<(), With<NumberField>>,
    parents: Query<&ChildOf>,
    fields: Query<
        (
            &NumberFieldValue,
            &NumberFieldRange,
            Option<&NumberFieldPrecision>,
        ),
        With<NumberField>,
    >,
    mut commands: Commands,
) {
    let key = &on.input;
    if !key.state.is_pressed() || key.repeat {
        return;
    }
    if !(key.key_code == KeyCode::Enter || matches!(key.logical_key, Key::Enter)) {
        return;
    }
    let input = on.focused_entity;
    let Ok((editable, edited)) = inputs.get(input) else {
        return;
    };
    if editable.allow_newlines || editable.is_composing() {
        return;
    }
    let Some(field) = field_of(input, &parents, &marker) else {
        return;
    };
    let Ok((value, range, precision)) = fields.get(field) else {
        return;
    };
    commit(
        input,
        editable,
        edited,
        field,
        (value.0, *range, precision),
        &mut commands,
    );
}

/// Focus leaving a number field's text commits the edit (see [`commit`]).
fn commit_on_blur(
    focus: Option<Res<InputFocus>>,
    mut previous: Local<Option<Entity>>,
    inputs: Query<(&EditableText, Has<NumberFieldEdited>), With<NumberFieldInput>>,
    marker: Query<(), With<NumberField>>,
    parents: Query<&ChildOf>,
    fields: Query<
        (
            &NumberFieldValue,
            &NumberFieldRange,
            Option<&NumberFieldPrecision>,
        ),
        With<NumberField>,
    >,
    mut commands: Commands,
) {
    let Some(focus) = focus else { return };
    if !focus.is_changed() {
        return;
    }
    let left = *previous;
    *previous = focus.get();
    if let Some(input) = left
        && Some(input) != focus.get()
        && let Ok((editable, edited)) = inputs.get(input)
        && let Some(field) = field_of(input, &parents, &marker)
        && let Ok((value, range, precision)) = fields.get(field)
    {
        commit(
            input,
            editable,
            edited,
            field,
            (value.0, *range, precision),
            &mut commands,
        );
    }
}

/// Put the committed value's text back in the buffer of every input that just
/// committed.
fn rollback_buffer(
    mut inputs: Query<(Entity, &mut EditableText), With<NumberFieldRollback>>,
    marker: Query<(), With<NumberField>>,
    parents: Query<&ChildOf>,
    fields: Query<(&NumberFieldValue, Option<&NumberFieldPrecision>), With<NumberField>>,
    mut commands: Commands,
) {
    for (input, mut editable) in &mut inputs {
        commands.entity(input).remove::<NumberFieldRollback>();
        let Some(field) = field_of(input, &parents, &marker) else {
            continue;
        };
        let Ok((value, precision)) = fields.get(field) else {
            continue;
        };
        set_buffer(&mut editable, &format_value(value.0, precision));
    }
}
