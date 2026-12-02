use bevy::ecs::event::EntityEvent;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;

use super::components::{
    NumberField, NumberFieldKind, NumberFieldPrecision, NumberFieldRange, NumberFieldStep,
    NumberFieldValue,
};
use crate::text_input::{EditableText, TextEdit, TextInput};

#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct NumberFieldValueChange {
    #[event_target]
    pub source: Entity,
    pub value: f32,
}

/// On `Activate` of a stepper Button, nudge the parent NumberField's
/// value by ±step, clamped to range.
pub(crate) fn stepper_on_activate(
    on: On<Activate>,
    steppers: Query<(&NumberFieldKind, &ChildOf)>,
    mut fields: Query<
        (
            Entity,
            &mut NumberFieldValue,
            &NumberFieldRange,
            &NumberFieldStep,
        ),
        With<NumberField>,
    >,
    mut commands: Commands,
) {
    let Ok((kind, parent)) = steppers.get(on.entity) else {
        return;
    };
    let Ok((entity, mut value, range, step)) = fields.get_mut(parent.0) else {
        return;
    };
    let delta = match kind {
        NumberFieldKind::Increment => step.0,
        NumberFieldKind::Decrement => -step.0,
    };
    let new_value = (value.0 + delta).clamp(range.min, range.max);
    if (new_value - value.0).abs() > f32::EPSILON {
        value.0 = new_value;
        commands.trigger(NumberFieldValueChange {
            source: entity,
            value: new_value,
        });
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

/// When the user edits the text directly, parse and write back to
/// `NumberFieldValue`. Path: `Changed<EditableText>` on the inner
/// → walk up to the surround → walk up to the NumberField parent.
pub(crate) fn sync_value_from_buffer(
    inner: Query<(&EditableText, &ChildOf), (Without<TextInput>, Changed<EditableText>)>,
    surrounds: Query<&ChildOf, With<TextInput>>,
    mut fields: Query<(Entity, &mut NumberFieldValue, &NumberFieldRange), With<NumberField>>,
    mut commands: Commands,
) {
    for (editable, parent) in &inner {
        let Ok(surround_parent) = surrounds.get(parent.0) else {
            continue;
        };
        let Ok((entity, mut value, range)) = fields.get_mut(surround_parent.0) else {
            continue;
        };
        let text_owned = editable.value().to_string();
        let text = text_owned.trim();
        let Ok(parsed) = text.parse::<f32>() else {
            continue;
        };
        let clamped = parsed.clamp(range.min, range.max);
        if (clamped - value.0).abs() > f32::EPSILON {
            value.0 = clamped;
            commands.trigger(NumberFieldValueChange {
                source: entity,
                value: clamped,
            });
        }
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
