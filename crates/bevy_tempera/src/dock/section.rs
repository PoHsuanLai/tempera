//! Section-stack chrome: card padding, row gaps, row height, label column.
//!
//! `bevy_tempera_dock` builds the frames, bodies, rows and cells with the layout
//! guarantees (declared row height, declared cell width, clipping) in its own
//! fallback geometry. This resolves those from the theme as each node appears,
//! with observers rather than a per-frame system, so a row never lays out
//! unstyled for a frame.

use bevy::prelude::*;
use bevy_tempera_dock::{RowHeight, SectionBody, SectionRow, SectionRowLabel, SectionStack};

use crate::theme::{ColorPalette, ControlSize, Metrics, Step, StyledNode};

/// Per-stack geometry. On the stack rather than in a resource, so an inspector
/// and a browser can size their rows differently. Inserted with defaults when a
/// [`SectionStack`] appears without one; read as each body, row and label is
/// built (a change applies to nodes built afterwards).
#[derive(Component, Debug, Clone, Copy, Reflect)]
#[reflect(Component, Default)]
pub struct SectionStyle {
    /// Width reserved for the label column of a labelled row.
    pub label_width: f32,
    /// Height of a [`RowHeight::Control`] row's control.
    #[reflect(ignore)]
    pub control: ControlSize,
    /// Gap between rows.
    #[reflect(ignore)]
    pub row_gap: Step,
    /// Padding inside a card body.
    #[reflect(ignore)]
    pub body_padding: Step,
}

impl Default for SectionStyle {
    fn default() -> Self {
        Self {
            label_width: 88.0,
            control: ControlSize::Sm,
            row_gap: Step::new(1),
            body_padding: Step::new(2),
        }
    }
}

/// The style of the nearest stack above `entity`, or the default.
fn style_above(
    entity: Entity,
    parents: &Query<&ChildOf>,
    styles: &Query<&SectionStyle, With<SectionStack>>,
) -> SectionStyle {
    parents
        .iter_ancestors(entity)
        .find_map(|ancestor| styles.get(ancestor).ok())
        .copied()
        .unwrap_or_default()
}

fn style_new_stack(add: On<Add<SectionStack>>, mut commands: Commands) {
    commands
        .entity(add.entity)
        .insert_if_new(SectionStyle::default());
}

fn style_new_body(
    add: On<Add<SectionBody>>,
    parents: Query<&ChildOf>,
    styles: Query<&SectionStyle, With<SectionStack>>,
    mut commands: Commands,
) {
    let style = style_above(add.entity, &parents, &styles);
    commands.entity(add.entity).insert(
        StyledNode::new()
            .padding_x(style.body_padding)
            .row_gap(style.row_gap),
    );
}

fn style_new_row(
    add: On<Add<SectionRow>>,
    metrics: Metrics,
    parents: Query<&ChildOf>,
    styles: Query<&SectionStyle, With<SectionStack>>,
    mut rows: Query<(&RowHeight, &mut Node)>,
) {
    let Ok((height, mut node)) = rows.get_mut(add.entity) else {
        return;
    };
    // `Content` rows give up their height by design; leave it alone.
    if *height == RowHeight::Control {
        let style = style_above(add.entity, &parents, &styles);
        let px = Val::Px(metrics.control(style.control).get());
        if node.height != px {
            node.height = px;
        }
    }
}

fn style_new_label(
    add: On<Add<SectionRowLabel>>,
    palette: Res<ColorPalette>,
    parents: Query<&ChildOf>,
    styles: Query<&SectionStyle, With<SectionStack>>,
    mut labels: Query<&mut Node>,
    mut commands: Commands,
) {
    let style = style_above(add.entity, &parents, &styles);
    if let Ok(mut node) = labels.get_mut(add.entity) {
        let width = Val::Px(style.label_width);
        if node.width != width {
            node.width = width;
        }
    }
    commands
        .entity(add.entity)
        .insert(TextColor(palette.muted_foreground));
}

/// A palette swap recolours labels that already exist.
fn repaint_labels(
    palette: Res<ColorPalette>,
    mut labels: Query<&mut TextColor, With<SectionRowLabel>>,
) {
    for mut color in &mut labels {
        if color.0 != palette.muted_foreground {
            color.0 = palette.muted_foreground;
        }
    }
}

pub(super) fn build(app: &mut App) {
    app.add_observer(style_new_stack)
        .add_observer(style_new_body)
        .add_observer(style_new_row)
        .add_observer(style_new_label)
        .add_systems(
            Update,
            repaint_labels
                .run_if(resource_changed::<ColorPalette>)
                .in_set(crate::TemperaSystems::Repaint),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_tempera_dock::{Row, Section, SectionId, SectionLabel, TemperaDockPlugin, add_row};

    use crate::theme::TemperaThemePlugin;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((TemperaDockPlugin, TemperaThemePlugin));
        build(&mut app);
        app
    }

    #[test]
    fn a_stack_gets_a_default_style_and_keeps_one_it_was_given() {
        let mut app = app();
        let plain = app.world_mut().spawn(SectionStack).id();
        let custom = app
            .world_mut()
            .spawn((
                SectionStack,
                SectionStyle {
                    label_width: 120.0,
                    ..default()
                },
            ))
            .id();

        assert_eq!(
            app.world().get::<SectionStyle>(plain).unwrap().label_width,
            88.0
        );
        assert_eq!(
            app.world().get::<SectionStyle>(custom).unwrap().label_width,
            120.0,
            "an explicit style is not overwritten by the default"
        );
    }

    #[test]
    fn bodies_rows_and_labels_are_styled_as_they_appear() {
        let mut app = app();
        let stack = app
            .world_mut()
            .spawn((
                SectionStack,
                SectionStyle {
                    label_width: 120.0,
                    ..default()
                },
            ))
            .id();
        app.world_mut().spawn((
            Section,
            SectionId::from("transport"),
            SectionLabel("TRANSPORT"),
            ChildOf(stack),
        ));
        app.update();

        let body = app
            .world_mut()
            .query_filtered::<Entity, With<SectionBody>>()
            .single(app.world())
            .expect("a body per section");
        assert!(
            app.world().get::<StyledNode>(body).is_some(),
            "the body takes its padding and gaps from the theme"
        );

        let mut state: bevy::ecs::system::SystemState<Commands> =
            bevy::ecs::system::SystemState::new(app.world_mut());
        let mut commands = state.get(app.world()).unwrap();
        add_row(&mut commands, body, Row::labelled("Volume"));
        add_row(&mut commands, body, Row::full_width().grows());
        state.apply(app.world_mut());

        let mut rows = app
            .world_mut()
            .query_filtered::<(&RowHeight, &Node), With<SectionRow>>();
        let rows: Vec<(RowHeight, Val)> = rows
            .iter(app.world())
            .map(|(h, n)| (*h, n.height))
            .collect();
        let metrics_height = {
            let mut s: bevy::ecs::system::SystemState<Metrics> =
                bevy::ecs::system::SystemState::new(app.world_mut());
            let m = s.get(app.world()).unwrap();
            m.control(ControlSize::Sm).get()
        };
        assert!(rows.contains(&(RowHeight::Control, Val::Px(metrics_height))));
        assert!(
            rows.iter()
                .any(|(h, n)| *h == RowHeight::Content && *n == Val::Auto),
            "a growing row keeps its content height"
        );

        let label_width = app
            .world_mut()
            .query_filtered::<&Node, With<SectionRowLabel>>()
            .single(app.world())
            .unwrap()
            .width;
        assert_eq!(
            label_width,
            Val::Px(120.0),
            "the label column follows the stack's style"
        );
    }
}
