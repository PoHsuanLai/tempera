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
                let formatted = match precision {
                    Some(p) => format!("{:.prec$}", value.0, prec = p.0),
                    None => format!("{}", value.0),
                };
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
