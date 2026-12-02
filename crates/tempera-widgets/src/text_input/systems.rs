//! Style-sync, placeholder visibility, and submit event for [`TextInput`].

use bevy::ecs::query::QueryData;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::{FocusedInput, InputFocus};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::EditableText;
use bevy::ui::{InteractionDisabled, Pressed};

use super::components::{SubmitText, TextInput, TextInputPlaceholder, TextInputVariant};
use crate::theme::ColorPalette;

/// Emit [`SubmitText`] when `Enter` is pressed inside a focused single-line
/// [`TextInput`].
pub(crate) fn submit_on_enter(
    on: On<FocusedInput<KeyboardInput>>,
    inputs: Query<&EditableText, With<bevy::ui_widgets::TextInput>>,
    mut writer: MessageWriter<SubmitText>,
    mut commands: Commands,
) {
    if !on.input.state.is_pressed() || on.input.repeat {
        return;
    }
    if !matches!(on.input.logical_key, Key::Enter) {
        return;
    }
    let Ok(editable) = inputs.get(on.focused_entity) else {
        return;
    };
    if editable.allow_newlines || editable.is_composing() {
        return;
    }
    let ev = SubmitText {
        entity: on.focused_entity,
        text: editable.value().to_string(),
    };
    writer.write(ev.clone());
    commands.trigger(ev);
}

/// Show/hide [`TextInputPlaceholder`] when [`EditableText`] changes or the
/// theme palette moves.
pub(crate) fn sync_placeholders(
    palette: Res<ColorPalette>,
    inputs: Query<(&EditableText, &Children), With<bevy::ui_widgets::TextInput>>,
    changed: Query<
        (),
        (
            With<bevy::ui_widgets::TextInput>,
            Or<(Changed<EditableText>, Added<EditableText>)>,
        ),
    >,
    mut placeholders: Query<(&mut Node, &mut TextColor), With<TextInputPlaceholder>>,
) {
    if changed.is_empty() && !palette.is_changed() {
        return;
    }
    for (editable, kids) in &inputs {
        let want_display = if editable.value().chars().next().is_none() {
            Display::Flex
        } else {
            Display::None
        };
        for child in kids.iter() {
            if let Ok((mut node, mut color)) = placeholders.get_mut(child) {
                if node.display != want_display {
                    node.display = want_display;
                }
                if color.0 != palette.muted_foreground {
                    color.0 = palette.muted_foreground;
                }
            }
        }
    }
}

/// One input's state and the two channels painted from it.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct InputPaintQuery {
    entity: Entity,
    hovered: &'static Hovered,
    pressed: Has<Pressed>,
    variant: Option<&'static TextInputVariant>,
    disabled: Has<InteractionDisabled>,
    bg: &'static mut BackgroundColor,
    border: &'static mut BorderColor,
}

pub(crate) fn repaint_text_input(
    palette: Res<ColorPalette>,
    focus: Res<InputFocus>,
    mut inputs: Query<InputPaintQuery, With<TextInput>>,
) {
    let focused = focus.get();
    for mut input in &mut inputs {
        let (entity, hovered, pressed, variant, disabled) = (
            input.entity,
            input.hovered,
            input.pressed,
            input.variant,
            input.disabled,
        );
        let (bg, border) = (&mut input.bg, &mut input.border);
        let alpha = if disabled { 0.5 } else { 1.0 };
        let hovered = !disabled && (hovered.get() || pressed);

        let paint =
            variant
                .copied()
                .unwrap_or_default()
                .paint(&palette, hovered, focused == Some(entity));

        let want_bg = BackgroundColor(with_alpha(paint.fill, alpha));
        if **bg != want_bg {
            **bg = want_bg;
        }
        let want_border = BorderColor::all(with_alpha(paint.edge, alpha));
        if **border != want_border {
            **border = want_border;
        }
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    let s = c.to_srgba();
    Color::srgba(s.red, s.green, s.blue, s.alpha * a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text_input::TextInputVariant;
    use crate::theme::ThemePlugin;

    /// Build an app running the real repaint system under its real run
    /// condition, so the gating is exercised too.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(ThemePlugin)
            .init_resource::<InputFocus>()
            .add_systems(
                Update,
                repaint_text_input.run_if(
                    crate::repaint_needed::<TextInput>
                        .or_else(resource_changed::<InputFocus>),
                ),
            );
        app
    }

    fn spawn(app: &mut App, variant: TextInputVariant) -> Entity {
        app.world_mut()
            .spawn((
                TextInput,
                variant,
                Node::default(),
                BackgroundColor(Color::NONE),
                BorderColor::all(Color::NONE),
                Hovered::default(),
            ))
            .id()
    }

    /// Compare colours by value, not by which `Color` variant holds them.
    ///
    /// `bevy`'s `Color` is an enum over colour spaces and its `PartialEq`
    /// compares the variant, so `Color::NONE` — a `LinearRgba` — is unequal
    /// to the visually identical `Srgba` the paint path produces. Only tests
    /// notice: production compares two values that both came from
    /// `with_alpha`, so they are always the same variant.
    fn colours(app: &App, e: Entity) -> (Srgba, Srgba) {
        (
            app.world().get::<BackgroundColor>(e).unwrap().0.to_srgba(),
            app.world().get::<BorderColor>(e).unwrap().top.to_srgba(),
        )
    }

    /// The system writes **both** channels, not just the border.
    ///
    /// It painted only `BorderColor` before this change, which is why a
    /// filled variant was not expressible: the fill it needs was whatever
    /// `spawn` happened to leave behind, and nothing could move it on hover.
    #[test]
    fn the_repaint_owns_the_fill_as_well_as_the_edge() {
        let mut app = app();
        let e = spawn(&mut app, TextInputVariant::Filled);
        app.update();

        let palette = app.world().resource::<crate::theme::ColorPalette>().clone();
        let (fill, edge) = colours(&app, e);
        assert_eq!(
            fill,
            palette.muted.to_srgba(),
            "the system did not paint the fill"
        );
        assert_eq!(edge, Color::NONE.to_srgba());
    }

    /// A consumer cannot re-skin an input from outside — and no longer needs
    /// to.
    ///
    /// This is the defect that started this work, pinned as a regression.
    /// dawai's chat panel spawned an input and immediately overwrote its
    /// `BackgroundColor` and `BorderColor`; the repaint puts them back. The
    /// test asserts the overwrite loses, because the fix is to ask for
    /// [`TextInputVariant::Filled`] rather than to make the system yield.
    #[test]
    fn an_outside_write_does_not_survive_the_repaint() {
        let mut app = app();
        let e = spawn(&mut app, TextInputVariant::default());
        app.update();
        let (fill_before, edge_before) = colours(&app, e);

        // What the old consumer-side patch did.
        app.world_mut()
            .entity_mut(e)
            .insert(BackgroundColor(Color::srgb(1.0, 0.0, 1.0)))
            .insert(BorderColor::all(Color::NONE));
        // Any repaint trigger: a palette swap stands in for focus moving.
        let palette = app.world().resource::<crate::theme::ColorPalette>().clone();
        app.insert_resource(palette);
        app.update();

        assert_eq!(
            colours(&app, e),
            (fill_before, edge_before),
            "an outside write survived — the widget has two writers again"
        );
    }

    /// Focus reaches the entity through the resource, for a variant with no
    /// resting edge.
    ///
    /// The pure-logic tests prove `paint` returns `ring`; this proves the
    /// system delivers it, including that the run condition fires on a focus
    /// change rather than only on interaction.
    #[test]
    fn focusing_a_filled_input_draws_its_ring() {
        let mut app = app();
        let e = spawn(&mut app, TextInputVariant::Filled);
        app.update();
        assert_eq!(colours(&app, e).1, Color::NONE.to_srgba());

        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(e, bevy::input_focus::FocusCause::Pressed);
        app.update();

        let palette = app.world().resource::<crate::theme::ColorPalette>().clone();
        assert_eq!(colours(&app, e).1, palette.ring.to_srgba());
    }
}
