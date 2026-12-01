//! A strip of chips for choosing a pane's page.
//!
//! [`page`](crate::page) says which page is showing and hides the rest; it
//! deliberately draws no chooser. This is one — a segmented control, styled as
//! a single pill, one chip per [`Page`] of the pane it charts.
//!
//! ```
//! use bevy::prelude::*;
//! use tempera_dock::{PageStrip, PaneRegistry};
//!
//! fn add_strip(mut commands: Commands, panes: Res<PaneRegistry>) {
//!     let pane = panes.get("center").expect("declared in the layout");
//!     commands.spawn((PageStrip(pane), ChildOf(pane)));
//! }
//! ```
//!
//! A strip runs along either [`Axis`] — a horizontal mode switcher and a
//! vertical tool rail are the same control turned ninety degrees, so they are
//! one implementation and not two. See [`PageStripStyle::axis`].
//!
//! # The strip is a view
//!
//! [`ActivePage`] on the pane is the state and its only owner. A chip reads it
//! to paint and writes it on click, and holds no selection of its own — delete
//! the strip and the pane still works, because a keybind, a command or a
//! dropdown sets the same field.
//!
//! That is why nothing here caches "am I selected". A chip that stored a `bool`
//! would go stale the moment something *other* than the strip changed the page,
//! and the strip would highlight the wrong chip with nothing pointing at the
//! cause. [`repaint_chips`] recomputes from [`ActivePage`] every time, which is
//! one comparison per chip.
//!
//! # The strip names its pane
//!
//! [`PageStrip`] is a Bevy relationship to the pane (its target component on
//! the pane is [`PageStrips`]) rather than a walk up the hierarchy, so a host
//! may put the strip anywhere — inside the pane, in a title bar, in a status
//! line at the other end of the window. A walk-up would forbid all but the
//! first. Bevy keeps both sides in step: despawn the pane and its strips lose
//! the link instead of dangling. A chip finds its pane through its parent
//! strip.
//!
//! # Chips are reconciled, not spawned once
//!
//! Pages appear when their crate is compiled in, which can be after the strip
//! exists. The implementation this replaces guarded with
//! `if !existing.is_empty() { return; }` and so showed a page registered at
//! startup and nothing after — a plugin ordering change was enough to lose a
//! chip. [`reconcile_chips`] diffs instead, in the same spirit as the dock's own
//! rebuild: declare the pages, resolve the chips.

use bevy::picking::events::PointerClick;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Checked;
use bevy_resvg::prelude::{SvgColor, UiSvg};
use tempera_theme::ColorPalette;

use crate::node::Axis;
use crate::page::{ActivePage, Page, PageIcon, PageId, PageLabel, PageOrder};

/// A chooser for the pages of `0`, the pane it charts.
///
/// Spawn one anywhere; it need not be a child of the pane. Chips are its
/// children and are reconciled from the pane's [`Page`] entities.
///
/// A [`Relationship`](bevy::ecs::relationship::Relationship): the pane gets a
/// [`PageStrips`] listing its strips.
#[derive(Component, Debug, PartialEq, Eq, Reflect)]
#[relationship(relationship_target = PageStrips)]
#[require(Node, PageStripStyle)]
#[reflect(Component)]
pub struct PageStrip(pub Entity);

/// The strips charting this pane. Maintained by Bevy from [`PageStrip`].
#[derive(Component, Debug, PartialEq, Eq, Reflect)]
#[relationship_target(relationship = PageStrip)]
#[reflect(Component)]
pub struct PageStrips(Vec<Entity>);

/// Which page a chip stands for.
///
/// The pane whose [`ActivePage`] a click writes is the chip's parent strip's
/// [`PageStrip`] target.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct PageChip {
    /// The page this chip selects.
    pub page: PageId,
}

/// Per-strip appearance. Every field resolves against the palette when unset,
/// so a host that inserts nothing still gets themed chips.
#[derive(Component, Debug, Clone, Copy, Reflect)]
#[reflect(Component, Default)]
pub struct PageStripStyle {
    /// Which way the strip runs. [`Axis::Row`] is a horizontal mode switcher;
    /// [`Axis::Column`] is a vertical tool rail.
    pub axis: Axis,
    /// Chip size **across** the strip, in logical pixels — a row's chip height,
    /// a column's chip width.
    ///
    /// Named for the direction rather than the dimension because which dimension
    /// it lands on depends on the axis, and a call site that picks the wrong one
    /// gets no error and no visible complaint from the layout pass — only a chip
    /// spanning the strip's full width. [`Axis::set_thickness`] resolves it.
    pub thickness: f32,
    /// Glyph size inside a chip.
    pub icon_size: f32,
    /// Font size of a chip's label, used when its page has no
    /// [`PageIcon`](crate::PageIcon).
    ///
    /// Separate from [`icon_size`](Self::icon_size) rather than reusing it:
    /// they coincide at the default but mean different things, and a host
    /// tuning glyph size to match a rail of icons would silently resize text
    /// it never mentioned.
    pub label_size: f32,
    /// Radius of the strip's two outer ends.
    pub end_radius: f32,
    /// Fill of the chosen chip. Falls back to `palette.primary`.
    pub selected: Option<Color>,
    /// Fill of the others. Falls back to `palette.muted`.
    pub resting: Option<Color>,
}

impl Default for PageStripStyle {
    fn default() -> Self {
        Self {
            axis: Axis::Row,
            thickness: 24.0,
            icon_size: 14.0,
            // `Typography::sm`. Written as a literal because this crate does
            // not read the ramp — a `PageStripStyle` is a plain value a host
            // can build without a `World`, and taking a `Res<Typography>` here
            // would make the default unconstructible in exactly the tests that
            // check it.
            label_size: 12.0,
            end_radius: 6.0,
            selected: None,
            resting: None,
        }
    }
}

/// Colours a chip can take, resolved once per repaint.
struct ChipColors {
    selected_bg: Color,
    resting_bg: Color,
    hovered_bg: Color,
    selected_fg: Color,
    resting_fg: Color,
}

impl ChipColors {
    fn resolve(style: &PageStripStyle, palette: &ColorPalette) -> Self {
        let selected_bg = style.selected.unwrap_or(palette.primary);
        let resting_bg = style.resting.unwrap_or(palette.muted);
        Self {
            selected_bg,
            resting_bg,
            // Lift toward the foreground rather than toward white, so the
            // hover reads the same in a light theme as in a dark one.
            hovered_bg: ColorPalette::step(resting_bg, palette.background, HOVER_LIFT),
            selected_fg: palette.primary_foreground,
            resting_fg: palette.muted_foreground,
        }
    }
}

/// How far a hovered chip steps away from its surface.
const HOVER_LIFT: f32 = 0.6;

/// Reconcile each strip's chips with its pane's pages: spawn a chip for a new
/// page, drop the chip of a gone page, rebuild only the content of a chip
/// whose label or icon changed, and re-order. A chip whose page did not change
/// keeps its entity, hover state and transitions.
///
/// One system for all of it because they share the sorted page list, and
/// because splitting them would let a frame land between "spawned" and
/// "ordered" — a chip appearing at the wrong end and jumping is visible.
///
/// Runs whenever a page is added, removed, reparented, reordered, relabelled
/// or given another icon, or a strip appeared or restyled. Gating on
/// `Changed<Children>` of the *pane* is not enough: a page's [`PageOrder`] or
/// label can change without the child set moving.
pub(crate) fn reconcile_chips(
    mut commands: Commands,
    strips: Query<(Entity, &PageStrip, &PageStripStyle, Option<&Children>)>,
    panes: Query<&Children>,
    pages: Query<(&PageId, Option<&PageLabel>, Option<&PageIcon>, &PageOrder), With<Page>>,
    chips: Query<&PageChip>,
    added: Query<(), Added<Page>>,
    moved: Query<(), (With<Page>, Or<(Changed<PageOrder>, Changed<ChildOf>)>)>,
    restyled: Query<&PageId, (With<Page>, Or<(Changed<PageLabel>, Changed<PageIcon>)>)>,
    new_strips: Query<(), Or<(Added<PageStrip>, Changed<PageStripStyle>)>>,
    mut removed: RemovedComponents<Page>,
    mut unparented: RemovedComponents<ChildOf>,
) {
    // `RemovedComponents` must be drained whether or not it is used, or the
    // events pile up until another trigger happens to fire.
    let any_removed = removed.read().count() > 0;
    let any_unparented = unparented.read().count() > 0;
    if added.is_empty()
        && moved.is_empty()
        && restyled.is_empty()
        && new_strips.is_empty()
        && !any_removed
        && !any_unparented
    {
        return;
    }
    let content_changed: Vec<&PageId> = restyled.iter().collect();

    for (strip_entity, strip, style, strip_children) in &strips {
        let axis = style.axis;
        let mut wanted: Vec<Candidate> = panes
            .get(strip.0)
            .map(|kids| {
                kids.iter()
                    .filter_map(|kid| pages.get(kid).ok())
                    .map(|(id, label, icon, order)| Candidate {
                        order: order.0,
                        id,
                        label,
                        icon,
                    })
                    .collect()
            })
            .unwrap_or_default();
        // Ties break on id so the order is total — two pages at the same
        // `PageOrder` must not swap places between frames.
        wanted.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(b.id)));

        let existing: Vec<(Entity, &PageId)> = strip_children
            .map(|kids| {
                kids.iter()
                    .filter_map(|kid| chips.get(kid).ok().map(|chip| (kid, &chip.page)))
                    .collect()
            })
            .unwrap_or_default();

        // The strip lays its chips out along its own axis. Written here rather
        // than left to the host: a strip whose style says `Column` but whose
        // node still flows as a row would put every chip's declared thickness
        // on the wrong dimension, which the layout pass reports as nothing.
        commands
            .entity(strip_entity)
            .entry::<Node>()
            .and_modify(move |mut node| {
                if node.flex_direction != axis.flex_direction() {
                    node.flex_direction = axis.flex_direction();
                }
            });

        // Chips whose page is gone.
        for (chip, page) in &existing {
            if !wanted.iter().any(|w| w.id == *page) {
                commands.entity(*chip).despawn();
            }
        }

        // One chip per wanted page, in order: the existing one (with its
        // content rebuilt only if the page's label or icon changed), else a
        // new one.
        let count = wanted.len();
        let mut ordered: Vec<Entity> = Vec::with_capacity(count);
        let mut kept_order: Vec<Entity> = Vec::with_capacity(count);
        for (index, want) in wanted.iter().enumerate() {
            let at = Placement {
                strip: strip_entity,
                index,
                count,
            };
            let chip = match existing.iter().find(|(_, page)| *page == want.id) {
                Some((chip, _)) => {
                    let chip = *chip;
                    kept_order.push(chip);
                    if content_changed.contains(&want.id) {
                        commands.entity(chip).despawn_related::<Children>();
                        commands.entity(chip).insert(Name::new(chip_name(want)));
                        spawn_chip_content(&mut commands, chip, style, want);
                    }
                    // Position and size are the strip's call, and both can
                    // move without the chip's page changing: a sibling came
                    // or went (end caps), or the style changed.
                    let (radius, style) = (
                        style.axis.end_caps(at.index, at.count, style.end_radius),
                        *style,
                    );
                    commands
                        .entity(chip)
                        .entry::<Node>()
                        .and_modify(move |mut node| {
                            node.border_radius = radius;
                            style.axis.set_thickness(&mut node, style.thickness);
                        });
                    chip
                }
                None => spawn_chip(&mut commands, &at, style, want),
            };
            ordered.push(chip);
        }

        // Only touch the child list when the order is not already right, so a
        // settled strip stays untouched. New chips are always out of place.
        let in_place = kept_order.len() == ordered.len()
            && existing
                .iter()
                .map(|(chip, _)| *chip)
                .filter(|chip| ordered.contains(chip))
                .eq(ordered.iter().copied());
        if !in_place {
            commands.entity(strip_entity).insert_children(0, &ordered);
        }
    }
}

/// One page that ought to have a chip, with the metadata the chip needs.
struct Candidate<'a> {
    order: i32,
    id: &'a PageId,
    label: Option<&'a PageLabel>,
    icon: Option<&'a PageIcon>,
}

/// Where a chip sits: its strip, and its position in it — which is what
/// decides the end-cap rounding.
struct Placement {
    strip: Entity,
    index: usize,
    count: usize,
}

/// The label if there is one, else the id — an inspector row reading
/// `page_chip::` and nothing else names nothing.
fn chip_name(page: &Candidate) -> String {
    let name = page
        .label
        .map_or_else(|| page.id.as_str().to_owned(), |label| label.0.to_owned());
    format!("tempera::page_chip::{name}")
}

/// One chip. Square inner corners, rounded outer ends, so the strip reads as a
/// single pill rather than a line of separate buttons.
///
/// Parented by the caller's child-list insert, which also decides its order.
fn spawn_chip(
    commands: &mut Commands,
    at: &Placement,
    style: &PageStripStyle,
    page: &Candidate,
) -> Entity {
    let mut node = Node {
        // Equal shares of the strip regardless of glyph size:
        // `flex_basis: 0` is what makes the grow split exact. Both are on the
        // *main* axis, so neither needs to know which axis that is.
        flex_grow: 1.0,
        flex_basis: Val::Px(0.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: style.axis.end_caps(at.index, at.count, style.end_radius),
        ..default()
    };
    // The one dimension that does depend on the axis. Written through `Axis`
    // rather than named here: on a column, `height` would be the chip's
    // *length* and the declared size would be silently ignored.
    style.axis.set_thickness(&mut node, style.thickness);

    let chip = commands
        .spawn((
            PageChip {
                page: page.id.clone(),
            },
            node,
            BackgroundColor(Color::NONE),
            Hovered::default(),
            Name::new(chip_name(page)),
            ChildOf(at.strip),
        ))
        .observe(on_chip_click)
        .id();
    spawn_chip_content(commands, chip, style, page);
    chip
}

/// What a chip shows: an icon if the page has one, else its label as text.
///
/// The label branch is not a nicety: a chip's own `Node` is
/// `flex_basis: 0` with no width, so **a chip with no child measures zero
/// and is invisible**. Before this existed, a page that set `PageLabel` and
/// no `PageIcon` — which `Page`'s required-components chain makes the
/// default, since `PageLabel` is required and `PageIcon` is deliberately
/// opt-in — got a chip that was correct in every respect except being
/// drawable. The strip's own tests did not catch it because each asserts on
/// `PageChip` identity, ordering or border radius, and all of those are
/// right on a zero-width chip.
fn spawn_chip_content(
    commands: &mut Commands,
    chip: Entity,
    style: &PageStripStyle,
    page: &Candidate,
) {
    if let Some(icon) = page.icon {
        commands.spawn((
            UiSvg(icon.0.clone()),
            Node {
                width: Val::Px(style.icon_size),
                height: Val::Px(style.icon_size),
                ..default()
            },
            // The chip is the click target; the glyph must not intercept.
            bevy::picking::Pickable::IGNORE,
            ChildOf(chip),
        ));
    } else {
        let name = page
            .label
            .map_or_else(|| page.id.as_str().to_owned(), |label| label.0.to_owned());
        commands.spawn((
            Text::new(name),
            TextFont {
                // `Px`, matching `Typography`'s ramp — its doc comment is
                // explicit that bevy_text reads these as logical pixels.
                font_size: FontSize::Px(style.label_size),
                ..default()
            },
            // Colour is `repaint_chips`' to decide — it resolves selected
            // against resting every frame, and a colour written here would be
            // a second writer of the same field that only ever loses.
            bevy::picking::Pickable::IGNORE,
            ChildOf(chip),
        ));
    }
}

/// Write the clicked chip's page onto its pane.
///
/// The only mutation in this module. A chip stores no selection — it names a
/// page and a pane, and [`ActivePage`] decides what that means.
fn on_chip_click(
    mut click: On<PointerClick>,
    chips: Query<(&PageChip, &ChildOf)>,
    strips: Query<&PageStrip>,
    mut panes: Query<&mut ActivePage>,
) {
    let Ok((chip, parent)) = chips.get(click.entity) else {
        return;
    };
    let Ok(strip) = strips.get(parent.parent()) else {
        return;
    };
    if let Ok(mut active) = panes.get_mut(strip.0)
        && !active.is(chip.page.as_str())
    {
        active.set(chip.page.clone());
    }
    click.propagate(false);
}

/// Paint each chip from its pane's [`ActivePage`] and its own hover.
///
/// Unfiltered rather than gated on `Changed<ActivePage>`, for the reason
/// [`crate::page`]'s neighbours give: a palette swap makes every chip stale at
/// once and no per-entity filter can say so. The write compares first, so a
/// settled strip costs one comparison per chip and marks nothing dirty.
///
/// [`Checked`] is declared alongside the fill so a host can style or query the
/// selection without re-deriving it, and so assistive tooling has something to
/// read. The colour is still resolved here — the marker is state, not paint.
pub(crate) fn repaint_chips(
    palette: Option<Res<ColorPalette>>,
    strips: Query<(&PageStrip, &PageStripStyle, Option<&Children>)>,
    panes: Query<&ActivePage>,
    mut chips: Query<(
        Entity,
        &PageChip,
        &Hovered,
        Has<Checked>,
        &mut BackgroundColor,
    )>,
    icons: Query<(Entity, Option<&SvgColor>), With<UiSvg>>,
    mut labels: Query<&mut TextColor, With<Text>>,
    children: Query<&Children>,
    mut commands: Commands,
) {
    // No palette means no theme plugin — a headless host or a test standing up
    // the dock alone. Chips keep their geometry and go unpainted, the same
    // choice the divider's hover tint makes.
    let Some(palette) = palette else { return };

    for (strip, style, strip_children) in &strips {
        let Some(strip_children) = strip_children else {
            continue;
        };
        let colors = ChipColors::resolve(style, &palette);

        for child in strip_children.iter() {
            let Ok((entity, chip, hovered, checked, mut bg)) = chips.get_mut(child) else {
                continue;
            };
            let selected = panes
                .get(strip.0)
                .is_ok_and(|active| active.is(chip.page.as_str()));
            let hovered = hovered.get();

            let want_bg = match (selected, hovered) {
                (true, _) => colors.selected_bg,
                (false, true) => colors.hovered_bg,
                (false, false) => colors.resting_bg,
            };
            if bg.0 != want_bg {
                bg.0 = want_bg;
            }

            if selected != checked {
                if selected {
                    commands.entity(entity).insert(Checked);
                } else {
                    commands.entity(entity).remove::<Checked>();
                }
            }

            let want_fg = if selected {
                colors.selected_fg
            } else {
                colors.resting_fg
            };
            // `SvgColor`, never `ImageNode`: `bevy_resvg` owns that component
            // and its insert query skips entities that already have one, so a
            // write here would make the glyph vanish rather than mis-tint.
            //
            // A chip's child is one or the other — an icon if the page has one,
            // else its label — so both arms run over the same children and only
            // one ever matches.
            if let Ok(kids) = children.get(entity) {
                for kid in kids.iter() {
                    if let Ok((icon, current)) = icons.get(kid)
                        && current.is_none_or(|c| c.0 != want_fg)
                    {
                        commands.entity(icon).insert(SvgColor(want_fg));
                    }
                    if let Ok(mut color) = labels.get_mut(kid)
                        && color.0 != want_fg
                    {
                        color.0 = want_fg;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Page;

    /// A pane with `pages` hung off it, and a strip charting it.
    fn app_with(pages: &[(&str, i32)]) -> (App, Entity, Entity) {
        app_on(Axis::Row, pages)
    }

    fn app_on(axis: Axis, pages: &[(&str, i32)]) -> (App, Entity, Entity) {
        let mut app = App::new();
        app.init_resource::<ColorPalette>()
            .add_systems(Update, (reconcile_chips, repaint_chips).chain());

        let pane = app.world_mut().spawn(ActivePage::none()).id();
        for (id, order) in pages {
            app.world_mut()
                .spawn((Page, PageId::from(*id), PageOrder(*order), ChildOf(pane)));
        }
        let strip = app
            .world_mut()
            .spawn((
                PageStrip(pane),
                PageStripStyle { axis, ..default() },
                ChildOf(pane),
            ))
            .id();
        app.update();
        (app, pane, strip)
    }

    /// A pane whose pages carry labels, and a strip charting it.
    ///
    /// Separate from [`app_on`] because that one leaves [`PageLabel`] at its
    /// default — which is the empty string, and an empty label is exactly the
    /// case that would make a "chips render their label" assertion pass
    /// vacuously.
    fn app_labelled(pages: &[(&str, &'static str)]) -> (App, Entity, Entity) {
        let mut app = App::new();
        app.init_resource::<ColorPalette>()
            .add_systems(Update, (reconcile_chips, repaint_chips).chain());

        let pane = app.world_mut().spawn(ActivePage::none()).id();
        for (index, (id, label)) in pages.iter().enumerate() {
            app.world_mut().spawn((
                Page,
                PageId::from(*id),
                PageLabel(label),
                PageOrder(index as i32 * 10),
                ChildOf(pane),
            ));
        }
        let strip = app
            .world_mut()
            .spawn((PageStrip(pane), PageStripStyle::default(), ChildOf(pane)))
            .id();
        app.update();
        (app, pane, strip)
    }

    /// The text each chip of `strip` draws, in chip order.
    fn chip_texts(app: &mut App, strip: Entity) -> Vec<String> {
        let chips: Vec<Entity> = app
            .world()
            .get::<Children>(strip)
            .map(|c| c.iter().collect())
            .unwrap_or_default();
        chips
            .into_iter()
            .filter(|c| app.world().get::<PageChip>(*c).is_some())
            .map(|chip| {
                let kids: Vec<Entity> = app
                    .world()
                    .get::<Children>(chip)
                    .map(|c| c.iter().collect())
                    .unwrap_or_default();
                kids.into_iter()
                    .filter_map(|kid| app.world().get::<Text>(kid))
                    .map(|text| text.0.clone())
                    .collect::<Vec<_>>()
                    .join("")
            })
            .collect()
    }

    #[test]
    fn a_chip_draws_its_label_when_the_page_has_no_icon() {
        // The defect this test was written for: `spawn_chip` computed the
        // label, used it for the `Name` component, and drew only a `PageIcon`.
        // A page with a label and no icon — which is the default, since
        // `PageLabel` is a required component and `PageIcon` is opt-in — got a
        // chip with **no children at all**.
        //
        // Every other test in this module passed on that chip, because
        // `PageChip` identity, ordering and border radius are all correct on
        // one. What is wrong is that it is empty, and therefore invisible.
        let (mut app, _, strip) = app_labelled(&[("timeline", "Timeline"), ("mixer", "Mixer")]);
        assert_eq!(chip_texts(&mut app, strip), ["Timeline", "Mixer"]);
    }

    #[test]
    fn a_chip_with_no_child_would_measure_zero() {
        // Why the test above is about *visibility* and not about text.
        //
        // A chip declares `flex_basis: 0` and `flex_grow: 1` on the main axis
        // and a fixed thickness across it, so its main-axis size comes entirely
        // from growing around its content. With no child there is nothing to
        // grow around: the layout resolves it to zero and the chip cannot be
        // seen or clicked, while every structural assertion still passes.
        let (app, _, strip) = app_labelled(&[("timeline", "Timeline")]);
        let chip = app
            .world()
            .get::<Children>(strip)
            .expect("the strip has chips")
            .iter()
            .next()
            .expect("one chip");

        let node = app.world().get::<Node>(chip).expect("a chip node");
        assert_eq!(
            node.flex_basis,
            Val::Px(0.0),
            "if this stops being zero the reasoning above no longer holds"
        );
        assert!(
            app.world()
                .get::<Children>(chip)
                .is_some_and(|kids| kids.len() == 1),
            "a chip must have exactly one child to have any size"
        );
    }

    #[test]
    fn a_label_takes_its_colour_from_the_selection() {
        // The label is painted by `repaint_chips`, the same system that tints
        // an icon — so a selected chip's text must follow its fill. Written
        // because the obvious implementation sets `TextColor` at spawn, which
        // is correct exactly once and then never updates.
        let (mut app, pane, strip) = app_labelled(&[("timeline", "Timeline"), ("mixer", "Mixer")]);
        app.world_mut()
            .entity_mut(pane)
            .insert(ActivePage::at("timeline"));
        app.update();

        let palette = app.world().resource::<ColorPalette>().clone();
        let colors: Vec<Color> = {
            let chips: Vec<Entity> = app
                .world()
                .get::<Children>(strip)
                .map(|c| c.iter().collect())
                .unwrap_or_default();
            chips
                .into_iter()
                .filter(|c| app.world().get::<PageChip>(*c).is_some())
                .filter_map(|chip| {
                    let kid = app.world().get::<Children>(chip)?.iter().next()?;
                    app.world().get::<TextColor>(kid).map(|c| c.0)
                })
                .collect()
        };

        assert_eq!(colors.len(), 2, "both chips draw a label");
        assert_eq!(
            colors[0], palette.primary_foreground,
            "the selected chip's label must read against its fill"
        );
        assert_eq!(
            colors[1], palette.muted_foreground,
            "an unselected chip's label must not"
        );
    }

    #[test]
    fn an_icon_still_wins_over_a_label() {
        // The label branch must not displace the icon one. A page with both
        // gets the glyph, which is what a narrow vertical rail depends on.
        let mut app = App::new();
        app.init_resource::<ColorPalette>()
            .add_systems(Update, (reconcile_chips, repaint_chips).chain());
        let pane = app.world_mut().spawn(ActivePage::none()).id();
        app.world_mut().spawn((
            Page,
            PageId::from("timeline"),
            PageLabel("Timeline"),
            PageIcon(Handle::default()),
            PageOrder(10),
            ChildOf(pane),
        ));
        let strip = app
            .world_mut()
            .spawn((PageStrip(pane), PageStripStyle::default(), ChildOf(pane)))
            .id();
        app.update();

        assert_eq!(
            chip_texts(&mut app, strip),
            [""],
            "a page with an icon must not also draw its label"
        );
    }

    fn chip_ids(app: &mut App, strip: Entity) -> Vec<String> {
        let kids: Vec<Entity> = app
            .world()
            .get::<Children>(strip)
            .map(|c| c.iter().collect())
            .unwrap_or_default();
        kids.iter()
            .filter_map(|k| app.world().get::<PageChip>(*k))
            .map(|c| c.page.0.clone())
            .collect()
    }

    #[test]
    fn a_chip_appears_for_every_page() {
        let (mut app, _, strip) = app_with(&[("timeline", 10), ("spectral", 20)]);
        assert_eq!(chip_ids(&mut app, strip), ["timeline", "spectral"]);
    }

    #[test]
    fn chips_follow_page_order_not_spawn_order() {
        let (mut app, _, strip) = app_with(&[("last", 30), ("first", 10), ("middle", 20)]);
        assert_eq!(chip_ids(&mut app, strip), ["first", "middle", "last"]);
    }

    #[test]
    fn a_page_registered_after_the_strip_still_gets_a_chip() {
        // The failure this widget exists to prevent: the implementation it
        // replaces returned early if any chip existed, so a mode whose crate
        // registered late was permanently unreachable.
        let (mut app, pane, strip) = app_with(&[("timeline", 10)]);
        assert_eq!(chip_ids(&mut app, strip).len(), 1);

        app.world_mut()
            .spawn((Page, PageId::from("spectral"), PageOrder(20), ChildOf(pane)));
        app.update();

        assert_eq!(chip_ids(&mut app, strip), ["timeline", "spectral"]);
    }

    #[test]
    fn a_removed_page_takes_its_chip_with_it() {
        let (mut app, pane, strip) = app_with(&[("timeline", 10), ("doomed", 20)]);

        let doomed = app
            .world_mut()
            .query_filtered::<(Entity, &PageId), With<Page>>()
            .iter(app.world())
            .find(|(_, id)| id.as_str() == "doomed")
            .map(|(e, _)| e)
            .expect("spawned");
        app.world_mut().entity_mut(doomed).despawn();
        app.update();

        assert_eq!(chip_ids(&mut app, strip), ["timeline"]);
        let _ = pane;
    }

    #[test]
    fn only_the_outer_corners_are_rounded() {
        // What makes the row read as one pill. Every inner corner square,
        // and the two ends rounded — an off-by-one here is the difference
        // between a segmented control and a row of loose buttons.
        let (app, _, strip) = app_with(&[("a", 10), ("b", 20), ("c", 30)]);
        let kids: Vec<Entity> = app.world().get::<Children>(strip).unwrap().iter().collect();
        let radii: Vec<BorderRadius> = kids
            .iter()
            .filter_map(|k| app.world().get::<Node>(*k))
            .map(|n| n.border_radius)
            .collect();

        let zero = CornerRadius::ZERO;
        assert_ne!(radii[0].top_left, zero, "first chip rounds its left");
        assert_eq!(radii[0].top_right, zero, "and squares its right");
        assert_eq!(radii[1].top_left, zero, "a middle chip is square");
        assert_eq!(radii[1].top_right, zero);
        assert_eq!(radii[2].top_left, zero, "last chip squares its left");
        assert_ne!(radii[2].top_right, zero, "and rounds its right");
    }

    #[test]
    fn a_lone_chip_rounds_both_ends() {
        // `index == 0 && index == last` — the case a first/last pair of
        // `if`s gets right and a `match` on position typically does not.
        let (app, _, strip) = app_with(&[("only", 10)]);
        let kid = app.world().get::<Children>(strip).unwrap()[0];
        let radius = app.world().get::<Node>(kid).unwrap().border_radius;

        assert_ne!(radius.top_left, CornerRadius::ZERO);
        assert_ne!(radius.top_right, CornerRadius::ZERO);
    }

    #[test]
    fn a_column_rounds_its_top_and_bottom_rather_than_its_sides() {
        // The end caps a row and a column round are *different corners*, not
        // the same pair renamed. Getting this wrong looks like a pill lying on
        // its side, which no assertion on a `Val` count would notice.
        let (app, _, strip) = app_on(Axis::Column, &[("a", 10), ("b", 20), ("c", 30)]);
        let kids: Vec<Entity> = app.world().get::<Children>(strip).unwrap().iter().collect();
        let radius_of = |e: Entity| app.world().get::<Node>(e).unwrap().border_radius;
        let zero = CornerRadius::ZERO;

        let first = radius_of(kids[0]);
        assert_ne!(first.top_left, zero, "the first chip rounds its top");
        assert_ne!(first.top_right, zero);
        assert_eq!(first.bottom_left, zero, "and squares its bottom");

        let last = radius_of(kids[2]);
        assert_eq!(last.top_left, zero, "the last chip squares its top");
        assert_ne!(last.bottom_left, zero, "and rounds its bottom");
        assert_ne!(last.bottom_right, zero);
    }

    #[test]
    fn a_strips_axis_reaches_its_container() {
        // The chips' own nodes are only half of it: a column whose container
        // still flows as a row stacks nothing.
        let (app, _, strip) = app_on(Axis::Column, &[("a", 10), ("b", 20)]);
        assert_eq!(
            app.world().get::<Node>(strip).unwrap().flex_direction,
            FlexDirection::Column
        );
    }

    #[test]
    fn clicking_a_chip_selects_its_page() {
        let (mut app, pane, strip) = app_with(&[("timeline", 10), ("spectral", 20)]);
        let kids: Vec<Entity> = app.world().get::<Children>(strip).unwrap().iter().collect();

        app.world_mut().trigger(click_at(kids[1]));
        app.update();

        assert_eq!(
            app.world().get::<ActivePage>(pane).unwrap().id(),
            Some("spectral")
        );
    }

    #[test]
    fn the_strip_reads_a_selection_it_did_not_make() {
        // The property that makes this a view: something else — a keybind, a
        // command, a restored session — writes `ActivePage`, and the strip
        // must follow. A chip caching its own selection passes every
        // click-driven test and fails exactly this one.
        let (mut app, pane, strip) = app_with(&[("timeline", 10), ("spectral", 20)]);

        app.world_mut()
            .entity_mut(pane)
            .insert(ActivePage::at("spectral"));
        app.update();

        let kids: Vec<Entity> = app.world().get::<Children>(strip).unwrap().iter().collect();
        assert!(
            app.world().get::<Checked>(kids[1]).is_some(),
            "the chip for the active page must read as chosen"
        );
        assert!(
            app.world().get::<Checked>(kids[0]).is_none(),
            "and no other chip may"
        );
    }

    #[test]
    fn the_chosen_chip_is_painted_apart_from_the_rest() {
        let (mut app, pane, strip) = app_with(&[("timeline", 10), ("spectral", 20)]);
        app.world_mut()
            .entity_mut(pane)
            .insert(ActivePage::at("timeline"));
        app.update();

        let kids: Vec<Entity> = app.world().get::<Children>(strip).unwrap().iter().collect();
        let chosen = app.world().get::<BackgroundColor>(kids[0]).unwrap().0;
        let other = app.world().get::<BackgroundColor>(kids[1]).unwrap().0;
        assert_ne!(chosen, other);
    }

    #[test]
    fn a_strip_whose_pages_did_not_change_keeps_its_chips() {
        // Re-spawning chips drops hover and restarts any transition, so a
        // reconcile that concerns some *other* pane must leave this strip
        // alone.
        //
        // An idle `app.update()` would not test this: the trigger gate at the
        // top of `reconcile_chips` returns before the per-strip diff, so the
        // diff itself would go unexercised and a broken one would still pass.
        // Adding a page elsewhere fires `Added<Page>` globally, which gets
        // past the gate and puts the diff on the hook.
        let (mut app, _, strip) = app_with(&[("a", 10), ("b", 20)]);
        let before: Vec<Entity> = app.world().get::<Children>(strip).unwrap().iter().collect();

        let elsewhere = app.world_mut().spawn(ActivePage::none()).id();
        app.world_mut().spawn((
            Page,
            PageId::from("other"),
            PageOrder(10),
            ChildOf(elsewhere),
        ));
        app.update();

        let after: Vec<Entity> = app.world().get::<Children>(strip).unwrap().iter().collect();
        assert_eq!(before, after, "chips must not churn");
    }

    fn chips_of(app: &App, strip: Entity) -> Vec<Entity> {
        app.world().get::<Children>(strip).unwrap().iter().collect()
    }

    #[test]
    fn a_relabelled_page_updates_its_chip_in_place() {
        let (mut app, pane, strip) = app_labelled(&[("a", "Alpha"), ("b", "Beta")]);
        let before = chips_of(&app, strip);

        let page = app
            .world_mut()
            .query_filtered::<(Entity, &PageId), With<Page>>()
            .iter(app.world())
            .find(|(_, id)| id.as_str() == "a")
            .map(|(e, _)| e)
            .unwrap();
        app.world_mut()
            .entity_mut(page)
            .insert(PageLabel("Renamed"));
        app.update();

        assert_eq!(chip_texts(&mut app, strip), ["Renamed", "Beta"]);
        assert_eq!(before, chips_of(&app, strip), "the chips themselves stay");
        let _ = pane;
    }

    #[test]
    fn a_page_moved_into_the_pane_gains_a_chip_and_keeps_the_rest() {
        let (mut app, pane, strip) = app_with(&[("a", 10), ("c", 30)]);
        let before = chips_of(&app, strip);

        let elsewhere = app.world_mut().spawn(ActivePage::none()).id();
        let wanderer = app
            .world_mut()
            .spawn((Page, PageId::from("b"), PageOrder(20), ChildOf(elsewhere)))
            .id();
        app.update();
        assert_eq!(chip_ids(&mut app, strip), ["a", "c"]);

        app.world_mut().entity_mut(wanderer).insert(ChildOf(pane));
        app.update();

        assert_eq!(chip_ids(&mut app, strip), ["a", "b", "c"]);
        let after = chips_of(&app, strip);
        assert_eq!(after[0], before[0], "existing chips are kept");
        assert_eq!(after[2], before[1]);
    }

    #[test]
    fn reordering_pages_reorders_the_same_chips() {
        let (mut app, _, strip) = app_with(&[("a", 10), ("b", 20)]);
        let before = chips_of(&app, strip);

        let a = app
            .world_mut()
            .query_filtered::<(Entity, &PageId), With<Page>>()
            .iter(app.world())
            .find(|(_, id)| id.as_str() == "a")
            .map(|(e, _)| e)
            .unwrap();
        app.world_mut().entity_mut(a).insert(PageOrder(30));
        app.update();

        assert_eq!(chip_ids(&mut app, strip), ["b", "a"]);
        let after = chips_of(&app, strip);
        assert_eq!(after, vec![before[1], before[0]], "same chips, new order");
    }

    #[test]
    fn a_pane_lists_the_strips_charting_it() {
        let (app, pane, strip) = app_with(&[("a", 10)]);
        assert_eq!(
            app.world().get::<PageStrips>(pane).unwrap().0,
            vec![strip],
            "the relationship target is kept by Bevy"
        );
    }

    #[test]
    fn a_strip_charting_a_pane_with_no_pages_is_empty_not_broken() {
        let (mut app, _, strip) = app_with(&[]);
        assert!(chip_ids(&mut app, strip).is_empty());
    }

    /// A primary-button click aimed at `entity`.
    ///
    /// Hand-built because `Pointer`'s `propagate` field is crate-private, so
    /// `Pointer::new` is the only way in from outside `bevy_picking`.
    fn click_at(entity: Entity) -> PointerClick {
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::backend::HitData;
        use bevy::picking::pointer::{Location, PointerButton, PointerId};

        PointerClick {
            entity,
            pointer: Pointer::new(
                PointerId::Mouse,
                Location {
                    // The colour-target-less variant: this crate has no
                    // `bevy_render`, and a click needs no surface to land on.
                    target: NormalizedRenderTarget::None {
                        width: 1,
                        height: 1,
                    },
                    position: Vec2::ZERO,
                },
            ),
            button: PointerButton::Primary,
            hit: HitData::new(entity, 0.0, None, None),
            duration: core::time::Duration::from_millis(1),
            count: 1,
        }
    }
}
