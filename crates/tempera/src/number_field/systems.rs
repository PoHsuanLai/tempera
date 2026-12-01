use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, ValueChange};

use super::components::{
    NumberField, NumberFieldKind, NumberFieldPrecision, NumberFieldRange, NumberFieldStep,
    NumberFieldValue,
};
use crate::text_input::{EditableText, SubmitText, TextEdit, TextInput};

/// On `Activate` of a stepper Button, propose the parent NumberField's value
/// ±step, clamped to range, as a final [`ValueChange<f32>`]. Does not write
/// [`NumberFieldValue`]; at a range edge, where the clamped value equals the
/// current one, nothing is proposed.
pub(crate) fn stepper_on_activate(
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

/// Opt-in observer: apply a [`ValueChange<f32>`] proposed by a number field to
/// its [`NumberFieldValue`], clamped to the field's range.
///
/// Not registered by tempera. Add it with `app.add_observer(number_field_self_update)`
/// or through [`crate::TemperaSelfUpdatePlugin`]. Without it (or an observer
/// of your own that writes `NumberFieldValue`) the field never changes.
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

/// Per-character gate for a number field's text buffer. Bevy's
/// `EditableTextFilter` only sees single characters, so this is just the
/// alphabet; [`is_partial_number`] judges the whole string.
pub(crate) fn number_char(c: char) -> bool {
    c.is_ascii_digit() || c == '.' || c == '-'
}

/// Whether `s` is a number, or a state on the way to one: `""`, `"-"`, `"1."`,
/// `"-.5"`. Rejects `"1.2.3"`, `"--5"` and `"5-"`.
pub(crate) fn is_partial_number(s: &str) -> bool {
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

fn format_value(value: f32, precision: Option<&NumberFieldPrecision>) -> String {
    match precision {
        Some(p) => format!("{:.prec$}", value, prec = p.0),
        None => format!("{value}"),
    }
}

/// Undo an edit that left the buffer in a state no number can grow out of
/// (`1.2.3`, `--5`, `5-`, a pasted `1-2`), by restoring the committed value's
/// text. Runs before [`sync_value_from_buffer`].
pub(crate) fn reject_invalid_buffer(
    mut inner: Query<
        (Entity, &mut EditableText, &ChildOf),
        (Without<TextInput>, Changed<EditableText>),
    >,
    surrounds: Query<&ChildOf, With<TextInput>>,
    fields: Query<(&NumberFieldValue, Option<&NumberFieldPrecision>), With<NumberField>>,
) {
    for (_, mut editable, parent) in &mut inner {
        if is_partial_number(editable.value().to_string().trim()) {
            continue;
        }
        let Ok(field) = surrounds.get(parent.0) else {
            continue;
        };
        let Ok((value, precision)) = fields.get(field.0) else {
            continue;
        };
        let restored = format_value(value.0, precision);
        editable.editor_mut().set_text(&restored);
        editable.queue_edit(TextEdit::TextEnd(false));
    }
}

/// Mirror `NumberFieldValue` into the inner [`EditableText`] buffer
/// so the field shows the current number. Only runs when the value
/// component is mutated.
///
/// Layout is two levels: `NumberField → surround (TextInput marker) →
/// inner (EditableText)`.
pub(crate) fn sync_buffer_from_value(
    fields: Query<
        (&NumberFieldValue, &Children, Option<&NumberFieldPrecision>),
        (With<NumberField>, Changed<NumberFieldValue>),
    >,
    surrounds: Query<&Children, With<TextInput>>,
    mut inner: Query<&mut EditableText, Without<TextInput>>,
) {
    for (value, kids, precision) in &fields {
        for child in kids.iter() {
            let Ok(surround_kids) = surrounds.get(child) else {
                continue;
            };
            for inner_id in surround_kids.iter() {
                let Ok(mut editable) = inner.get_mut(inner_id) else {
                    continue;
                };
                let formatted = format_value(value.0, precision);
                if editable.value().chars().eq(formatted.chars()) {
                    continue;
                }
                editable.editor_mut().set_text(&formatted);
                editable.queue_edit(TextEdit::TextEnd(false));
            }
        }
    }
}

/// While the user types, propose the parsed, range-clamped buffer as a
/// non-final [`ValueChange<f32>`]. Path: `Changed<EditableText>` on the inner
/// → walk up to the surround → walk up to the NumberField parent.
///
/// This never writes [`NumberFieldValue`]. A buffer that merely shows the
/// committed value (including one the precision rounded) proposes nothing, so
/// a value set by the app does not echo back as a change.
pub(crate) fn propose_from_buffer(
    inner: Query<(&EditableText, &ChildOf), (Without<TextInput>, Changed<EditableText>)>,
    surrounds: Query<&ChildOf, With<TextInput>>,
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
    for (editable, parent) in &inner {
        let Ok(surround_parent) = surrounds.get(parent.0) else {
            continue;
        };
        let Ok((value, range, precision)) = fields.get(surround_parent.0) else {
            continue;
        };
        let text_owned = editable.value().to_string();
        let text = text_owned.trim();
        if text == format_value(value.0, precision) {
            continue;
        }
        let Ok(parsed) = text.parse::<f32>() else {
            continue;
        };
        let clamped = parsed.clamp(range.min, range.max);
        if (clamped - value.0).abs() > f32::EPSILON {
            commands.trigger(ValueChange {
                source: surround_parent.0,
                value: clamped,
                is_final: false,
            });
        }
    }
}

/// Finish an edit of the field behind `inner` (the `EditableText` entity):
/// propose the parsed buffer as a final [`ValueChange<f32>`] when it parses,
/// then put the committed value's text back in the buffer.
///
/// The second step is the rollback: whether the buffer was unparseable, or
/// the app declined (or never applied) the proposal, the field ends up
/// showing what [`NumberFieldValue`] actually holds.
fn commit_buffer(world: &mut World, inner: Entity) {
    let Some(surround) = world.get::<ChildOf>(inner).map(|c| c.0) else {
        return;
    };
    if !world.entity(surround).contains::<TextInput>() {
        return;
    }
    let Some(field) = world.get::<ChildOf>(surround).map(|c| c.0) else {
        return;
    };
    if !world.entity(field).contains::<NumberField>() {
        return;
    }
    let Some(editable) = world.get::<EditableText>(inner) else {
        return;
    };
    let text_owned = editable.value().to_string();
    if let Ok(parsed) = text_owned.trim().parse::<f32>() {
        let range = world
            .get::<NumberFieldRange>(field)
            .copied()
            .unwrap_or_default();
        world.trigger(ValueChange {
            source: field,
            value: parsed.clamp(range.min, range.max),
            is_final: true,
        });
    }
    // Observers have run; show whatever was actually committed.
    let committed = world.get::<NumberFieldValue>(field).map_or(0.0, |v| v.0);
    let formatted = format_value(committed, world.get::<NumberFieldPrecision>(field));
    if let Some(mut editable) = world.get_mut::<EditableText>(inner)
        && !editable.value().chars().eq(formatted.chars())
    {
        editable.editor_mut().set_text(&formatted);
        editable.queue_edit(TextEdit::TextEnd(false));
    }
}

/// Enter in a number field's text: commit the edit (see [`commit_buffer`]).
pub(crate) fn commit_on_submit(on: On<SubmitText>, mut commands: Commands) {
    let inner = on.entity;
    commands.queue(move |world: &mut World| commit_buffer(world, inner));
}

/// Focus leaving a number field's text: commit the edit (see
/// [`commit_buffer`]).
pub(crate) fn commit_on_blur(
    focus: Res<InputFocus>,
    mut previous: Local<Option<Entity>>,
    mut commands: Commands,
) {
    if !focus.is_changed() {
        return;
    }
    let left = *previous;
    *previous = focus.get();
    if let Some(inner) = left
        && Some(inner) != focus.get()
    {
        commands.queue(move |world: &mut World| commit_buffer(world, inner));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_numbers_are_allowed_and_malformed_ones_are_not() {
        for ok in ["", "-", "1", "1.", "-.5", ".", "-1.25", "007"] {
            assert!(is_partial_number(ok), "{ok:?} should be accepted");
        }
        for bad in ["1.2.3", "--5", "5-", "1-2", "a", "1e5", "- 5", "+5"] {
            assert!(!is_partial_number(bad), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn a_malformed_edit_is_rolled_back_to_the_committed_value() {
        let mut app = App::new();
        app.add_systems(Update, reject_invalid_buffer);
        let inner = app.world_mut().spawn(EditableText::new("1.2.3")).id();
        let surround = app.world_mut().spawn(TextInput).add_child(inner).id();
        app.world_mut()
            .spawn((NumberField, NumberFieldValue(1.2)))
            .add_child(surround);
        app.update();
        assert_eq!(
            app.world()
                .get::<EditableText>(inner)
                .unwrap()
                .value()
                .to_string(),
            "1.2"
        );
    }
}
