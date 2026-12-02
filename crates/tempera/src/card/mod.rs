//! Card — a titled panel whose body collapses.
//!
//! ```ignore
//! let parts = spawn_card(&mut commands, &style, parent, "Transport", true);
//! commands.entity(parts.body).with_children(|b| { /* section content */ });
//! ```
//!
//! # Collapse is Bevy's `Checked` on a `Checkbox`
//!
//! The behaviour is `tempera_widgets::card`. The header is a Bevy `Checkbox`
//! and `Checked` on it means *expanded*, as in `bevy_feathers`' disclosure
//! toggle. A click, Enter or Space on the header **proposes**
//! `ValueChange<bool>` (the new expanded state) and changes nothing: write
//! `Checked` yourself, or add `checkbox_self_update` (or
//! [`TemperaSelfUpdatePlugin`](crate::TemperaSelfUpdatePlugin)). The body's
//! `Display` and the chevron then follow.
//!
//! # It collapses, it does not rebuild
//!
//! Collapsing sets the body's `Display` and nothing else, so the body keeps
//! its children, its layout and any widget state inside across a collapse and
//! re-expand.
//!
//! # What it does not do
//!
//! No accordion behaviour: which cards may be open at once is a property of
//! the *panel*. A caller wanting an accordion observes the header's
//! `ValueChange<bool>` and closes the rest.

use bevy::prelude::*;

mod components;
mod spawn;
mod systems;

pub use components::{CardChevron, CardTitle};
pub use spawn::{CardParts, CardStyle, CardTokens, spawn_card};
pub use tempera_widgets::card::{Card, CardBehaviorPlugin, CardBody, CardHeader};

/// Chevron art for [`Card`]s, and their repaint. The collapse itself is
/// `tempera_widgets::card`.
pub struct CardPlugin;

impl Plugin for CardPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<spawn::CardTokens>();
        if !app.is_plugin_added::<tempera_widgets::TemperaWidgetsPlugin>() {
            app.add_plugins(tempera_widgets::TemperaWidgetsPlugin);
        }
        app.init_resource::<CardTokens>()
            .register_type::<CardTitle>()
            .register_type::<CardChevron>()
            .add_systems(
                Update,
                (
                    systems::apply_card_chevron.in_set(crate::TemperaSystems::Sync),
                    systems::repaint_cards
                        .run_if(crate::theme::palette_changed)
                        .in_set(crate::TemperaSystems::Repaint),
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ColorPalette, Tokens};
    use bevy::ui::Checked;
    use bevy_resvg::prelude::{SvgAsset, SvgColor, UiSvg};

    fn test_app() -> App {
        let mut app = crate::test_support::host_app();
        app.add_plugins((crate::theme::ThemePlugin, CardPlugin))
            .init_resource::<Assets<SvgAsset>>();
        app
    }

    fn spawn(app: &mut App, expanded: bool) -> CardParts {
        let parent = app.world_mut().spawn(Node::default()).id();
        let mut sys: bevy::ecs::system::SystemState<(Commands, CardStyle)> =
            bevy::ecs::system::SystemState::new(app.world_mut());
        let parts = {
            let (mut commands, style) = sys.get(app.world()).expect("theme present");
            spawn_card(&mut commands, &style, parent, "Section", expanded)
        };
        sys.apply(app.world_mut());
        parts
    }

    fn display(app: &App, body: Entity) -> Display {
        app.world().get::<Node>(body).unwrap().display
    }

    fn chevron_of(app: &mut App, _card: Entity) -> Entity {
        app.world_mut()
            .query_filtered::<Entity, With<CardChevron>>()
            .iter(app.world())
            .next()
            .expect("a card has a chevron")
    }

    #[test]
    fn a_collapsed_card_hides_its_body_and_an_expanded_one_shows_it() {
        let mut app = test_app();
        let open = spawn(&mut app, true);
        let shut = spawn(&mut app, false);
        app.update();

        assert_eq!(display(&app, open.body), Display::Flex);
        assert_eq!(display(&app, shut.body), Display::None);
        assert!(app.world().get::<Checked>(open.header).is_some());
        assert!(app.world().get::<Checked>(shut.header).is_none());
    }

    #[test]
    fn collapsing_a_card_reaches_its_body() {
        // `Changed<T>` does not fire on removal, and collapsing *is* a
        // removal — so a system filtered on `Changed<Checked>` leaves
        // the body visible after the first collapse and the click reads as
        // ignored. dawai's version stored a `CardCollapsed(bool)` partly to
        // dodge this; a marker plus an unfiltered compare-first system is
        // the fix `tree_row` already uses.
        let mut app = test_app();
        let parts = spawn(&mut app, true);
        app.update();
        assert_eq!(display(&app, parts.body), Display::Flex);

        app.world_mut().entity_mut(parts.header).remove::<Checked>();
        app.update();
        assert_eq!(display(&app, parts.body), Display::None);

        app.world_mut().entity_mut(parts.header).insert(Checked);
        app.update();
        assert_eq!(display(&app, parts.body), Display::Flex);
    }

    #[test]
    fn the_chevron_follows_the_state_in_both_directions() {
        // dawai's card set the chevron art once, from a system that only
        // looked for chevrons *without* an `ImageNode` — so it pointed down
        // forever regardless of whether the card was open.
        let mut app = test_app();
        let (down, right) = {
            let images = app.world_mut().resource_mut::<Assets<SvgAsset>>();
            (images.reserve_handle(), images.reserve_handle())
        };
        {
            let mut tokens = app.world_mut().resource_mut::<CardTokens>();
            tokens.chevron_expanded = Some(down.clone());
            tokens.chevron_collapsed = Some(right.clone());
        }

        let parts = spawn(&mut app, true);
        app.update();
        let chevron = chevron_of(&mut app, parts.card);
        assert_eq!(app.world().get::<UiSvg>(chevron).unwrap().0, down);

        app.world_mut().entity_mut(parts.header).remove::<Checked>();
        app.update();
        assert_eq!(app.world().get::<UiSvg>(chevron).unwrap().0, right);
    }

    #[test]
    fn the_chevron_slot_is_reserved_before_the_art_arrives() {
        // Handles load asynchronously. Without a reserved box the title
        // shifts sideways the frame the image lands.
        let mut app = test_app();
        let parts = spawn(&mut app, true);
        app.update();

        let chevron = chevron_of(&mut app, parts.card);
        assert!(
            app.world().get::<UiSvg>(chevron).is_none(),
            "no art was supplied"
        );
        assert!(matches!(
            app.world().get::<Node>(chevron).unwrap().width,
            Val::Px(v) if v > 0.0
        ));
    }

    #[test]
    fn a_body_keeps_its_contents_across_a_collapse() {
        // Collapsing sets `Display` and nothing else. A card that despawned
        // its body would lose scroll position and every in-progress edit
        // inside it.
        let mut app = test_app();
        let parts = spawn(&mut app, true);
        let content = app
            .world_mut()
            .spawn((Node::default(), ChildOf(parts.body)))
            .id();
        app.update();

        app.world_mut().entity_mut(parts.header).remove::<Checked>();
        app.update();
        app.world_mut().entity_mut(parts.header).insert(Checked);
        app.update();

        assert!(app.world().get_entity(content).is_ok(), "content survived");
        assert_eq!(
            app.world().get::<ChildOf>(content).unwrap().0,
            parts.body,
            "content stayed in the body"
        );
    }

    #[test]
    fn a_card_reads_its_geometry_from_the_theme() {
        // The values dawai hardcoded — CARD_BG, CARD_RADIUS, HEADER_HEIGHT.
        let mut app = test_app();
        let parts = spawn(&mut app, true);
        app.update();

        let tokens = *app.world().resource::<Tokens>();
        let palette = app.world().resource::<ColorPalette>().clone();
        assert_eq!(
            app.world().get::<BackgroundColor>(parts.card).unwrap().0,
            palette.card
        );

        let header = app.world().get::<Children>(parts.card).unwrap()[0];
        assert_eq!(
            app.world().get::<Node>(header).unwrap().height,
            Val::Px(tokens.sizing.control_sm.get())
        );
    }

    #[test]
    fn recolouring_the_palette_reaches_a_chevron() {
        let mut app = test_app();
        let handle = app
            .world_mut()
            .resource_mut::<Assets<SvgAsset>>()
            .reserve_handle();
        app.world_mut()
            .resource_mut::<CardTokens>()
            .chevron_expanded = Some(handle);
        let parts = spawn(&mut app, true);
        app.update();

        let recoloured = Color::srgb(0.2, 0.9, 0.4);
        app.world_mut()
            .resource_mut::<ColorPalette>()
            .muted_foreground = recoloured;
        app.update();

        let chevron = chevron_of(&mut app, parts.card);
        assert_eq!(app.world().get::<SvgColor>(chevron).unwrap().0, recoloured);
    }

    /// Tempera declares the icon; it never writes the `ImageNode`.
    ///
    /// `bevy_resvg` owns that component — it inserts one when the SVG
    /// finishes loading and writes its `color` from `SvgColor`. If tempera
    /// wrote it too, the tint would depend on which system happened to run
    /// last, and the glyph would be the wrong colour intermittently.
    ///
    /// Worse, `bevy_resvg`'s insert query is filtered `Without<ImageNode>`:
    /// an `ImageNode` written here would make the plugin skip the entity
    /// entirely, and the icon would never appear at all. Both failures are
    /// invisible in a headless test that only checks colours, which is why
    /// this asserts on the component's *absence*.
    #[test]
    fn tempera_never_writes_the_image_node() {
        let mut app = test_app();
        let handle = app
            .world_mut()
            .resource_mut::<Assets<SvgAsset>>()
            .reserve_handle();
        app.world_mut()
            .resource_mut::<CardTokens>()
            .chevron_expanded = Some(handle);
        let parts = spawn(&mut app, true);
        app.update();
        app.update();

        let chevron = chevron_of(&mut app, parts.card);
        assert!(
            app.world().get::<UiSvg>(chevron).is_some(),
            "the chevron should carry the art tempera declared"
        );
        assert!(
            app.world().get::<ImageNode>(chevron).is_none(),
            "tempera wrote an ImageNode; bevy_resvg owns that component and \
             its insert query skips entities that already have one"
        );
    }

    #[test]
    fn a_card_already_on_screen_follows_a_density_change() {
        // The property the whole move exists for. Geometry read once inside
        // `spawn_card` reached only cards spawned *after* a theme change;
        // every card already on screen kept the size it was born with. That
        // is invisible until something actually changes the theme, which is
        // why it survived until scenes forced the question.
        let mut app = test_app();
        let parts = spawn(&mut app, true);
        app.update();

        let header = app.world().get::<Children>(parts.card).unwrap()[0];
        let before = app.world().get::<Node>(header).unwrap().height;

        let spacious = crate::theme::ThemeConfig {
            density: crate::theme::Density::Spacious,
            ..default()
        };
        app.insert_resource(spacious)
            .insert_resource(spacious.build().expect("spacious is coherent"));
        app.update();

        let after = app.world().get::<Node>(header).unwrap().height;
        assert_ne!(before, after, "a live card must follow the density");
        assert_eq!(
            after,
            Val::Px(spacious.build().unwrap().sizing.control_sm.get())
        );
    }

    #[test]
    fn an_idle_frame_leaves_a_card_untouched() {
        // Two guards stand between an idle frame and a wasted taffy upload:
        // the run condition stops the system, and compare-before-write stops
        // the `DerefMut`. This covers the *second*, by re-running the system
        // deliberately — touching the config makes the condition fire, but
        // the values it computes are identical, so nothing should move.
        //
        // (`bevy_ui` gates its upload on `Ref<Node>::is_changed()`, and a
        // `DerefMut` sets that flag whether or not the value actually
        // changed.)
        let mut app = test_app();
        spawn(&mut app, true);
        app.update();

        // Re-insert an identical `Tokens`. `apply_styled_nodes` sees the
        // resource change and genuinely re-runs — but every value it
        // computes is the same, so compare-before-write should leave every
        // `Node` alone.
        //
        // Counted from *inside* the schedule, immediately after the system:
        // change ticks advance between frames, so reading `is_changed` from
        // outside `app.update()` reports nothing regardless.
        #[derive(Resource, Default)]
        struct Dirtied(usize);

        fn count_dirty(mut d: ResMut<Dirtied>, nodes: Query<Ref<Node>>) {
            d.0 += nodes.iter().filter(|n| n.is_changed()).count();
        }

        app.init_resource::<Dirtied>()
            .add_systems(Update, count_dirty.after(crate::theme::apply_styled_nodes));
        app.update();
        app.world_mut().resource_mut::<Dirtied>().0 = 0;

        let same = *app.world().resource::<crate::theme::Tokens>();
        app.insert_resource(same);
        app.update();

        let touched = app.world().resource::<Dirtied>().0;
        assert_eq!(
            touched, 0,
            "a no-op recompute dirtied {touched} nodes, forcing a taffy upload"
        );
    }
}
