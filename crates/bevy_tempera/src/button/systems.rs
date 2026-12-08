//! Single repaint system. Reads each button's variant + size + state
//! (`Pressed` / `Hovered` / `InteractionDisabled`) and writes its
//! `BackgroundColor` + `BorderColor`. The text color sits on the child
//! `Text` node and is a Feathers `ThemeTextColor`: a palette switch repaints
//! it with no help from here, and only a variant flip swaps the token.

use bevy::ecs::query::QueryData;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy_resvg::prelude::{SvgColor, UiSvg};

use super::components::{ButtonVariant, IconTint};
use super::spawn::{ButtonStyle, VariantVisuals, label_token, variant_visuals};
use crate::theme::ThemeTextColor;
use bevy::ui::Selected;

/// Read-side projection over a button entity. Naming the projection
/// keeps the iteration loop concise and surfaces the dependency set.
#[derive(QueryData)]
pub struct ButtonPaint {
    entity: Entity,
    variant: Option<&'static ButtonVariant>,
    hovered: &'static Hovered,
    pressed: Has<Pressed>,
    disabled: Has<InteractionDisabled>,
    selected: Has<Selected>,
}

#[derive(QueryData)]
#[query_data(mutable)]
pub struct ButtonPaintMut {
    bg: &'static mut BackgroundColor,
    border: &'static mut BorderColor,
}

/// Repaint every `Button` based on its current state. Cheap — only
/// writes when the resulting color differs from the current one.
pub fn repaint_buttons(
    style: ButtonStyle,
    mut buttons: Query<(ButtonPaint, ButtonPaintMut), With<super::TemperaButton>>,
) {
    for (state, mut visual) in &mut buttons {
        let variant = state.variant.copied().unwrap_or_default();
        let v = variant_visuals(variant, &style.palette);

        let (bg, border) = resting_or_state(
            &v,
            state.hovered.get(),
            state.pressed,
            state.disabled,
            state.selected,
        );

        if visual.bg.0 != bg {
            *visual.bg = BackgroundColor(bg);
        }
        // BorderColor compares structurally; comparing the all-side color
        // is enough for our uniform borders.
        if visual.border.top != border {
            *visual.border = BorderColor::all(border);
        }
    }
}

/// Keep each button's label token in step with its variant.
///
/// The label is painted by Feathers from a `ThemeTextColor`, so a palette
/// switch needs nothing from here; only a variant change moves the token. The
/// token is compared before writing so an unchanged one marks nothing.
pub fn repaint_button_labels(
    mut commands: Commands,
    buttons: Query<
        (&ButtonVariant, &Children),
        (With<super::TemperaButton>, Changed<ButtonVariant>),
    >,
    labels: Query<&ThemeTextColor>,
) {
    for (variant, kids) in &buttons {
        let want = label_token(*variant);
        for kid in kids.iter() {
            // `ThemeTextColor` is immutable: swapping it is an insert, which
            // is also what makes Feathers repaint the label.
            if let Ok(token) = labels.get(kid)
                && token.0 != want
            {
                commands.entity(kid).insert(ThemeTextColor(want.clone()));
            }
        }
    }
}

/// Resolve the fill and border for one button's current state.
///
/// The order is deliberate: disabled beats everything, then pressed, then
/// hover, then selection, then rest. Selection sits *below* hover so a
/// selected button still lights up under the pointer — a selected control
/// that stops responding reads as disabled.
///
/// Takes no palette: every colour a state can need is already resolved on
/// [`VariantVisuals`]. It used to need one because the selected fill was
/// computed here, on the spot, from `bg_resting`.
fn resting_or_state(
    v: &VariantVisuals,
    hovered: bool,
    pressed: bool,
    disabled: bool,
    selected: bool,
) -> (Color, Color) {
    if disabled {
        return (
            with_alpha(v.bg_resting, 0.5),
            with_alpha(v.border_resting, 0.5),
        );
    }
    if pressed {
        return (v.bg_pressed, v.border_resting);
    }
    if hovered {
        return (v.bg_hover, v.border_resting);
    }
    if selected {
        (v.bg_selected, v.border_resting)
    } else {
        (v.bg_resting, v.border_resting)
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    let s = c.to_srgba();
    Color::srgba(s.red, s.green, s.blue, s.alpha * a)
}

/// For buttons with [`IconTint`], write the appropriate icon color onto
/// any direct icon child. Pairs with the [`ButtonVariant::Ghost`]
/// no-surface look — toolbar glyphs (sidebar toggles, chevrons) recolor on
/// hover instead of filling a background.
///
/// # Why this writes both `SvgColor` and `ImageNode.color`
///
/// `SvgColor` is the declaration and it is not enough on its own.
/// `bevy_resvg` reads it in exactly one place — `handle_ui_svg_loaded`, whose
/// query is filtered `Without<ImageNode>` and which seeds `ImageNode.color`
/// at the moment it creates the node. Once that node exists the entity leaves
/// the query for good, and no later `SvgColor` is ever consulted:
/// `handle_ui_svg_modified` reacts to the *asset* changing, not the tint.
///
/// An SVG loads asynchronously, so the `ImageNode` appears some frames after
/// the button. A tint written before then is picked up; one written after is
/// silently ignored, and the icon keeps `Color::default()` — black, multiplied
/// with the glyph. On a dark toolbar that is an invisible icon with nothing
/// logged and no failing assertion, which is exactly how it shipped.
///
/// Writing both is not a two-writer race: `bevy_resvg` touches
/// `ImageNode.color` only on the frame it inserts the component, and this runs
/// on every frame after. The two never write it in the same frame, and they
/// agree on the value regardless.
pub fn repaint_icon_tints(
    mut commands: Commands,
    buttons: Query<
        (
            &IconTint,
            &Hovered,
            Has<Pressed>,
            Has<InteractionDisabled>,
            &Children,
        ),
        With<super::TemperaButton>,
    >,
    mut icons: Query<(Option<&SvgColor>, Option<&mut ImageNode>), With<UiSvg>>,
) {
    for (tint, hovered, pressed, disabled, kids) in &buttons {
        let mut color = if !disabled && (hovered.get() || pressed) {
            tint.hover
        } else {
            tint.resting
        };
        if disabled {
            color = with_alpha(color, 0.5);
        }
        for child in kids.iter() {
            let Ok((current, image)) = icons.get_mut(child) else {
                continue;
            };
            // Only write on a change. `SvgColor` drives a `Changed`-filtered
            // system inside `bevy_resvg`, so an unconditional insert would
            // re-tint every icon every frame.
            if current.is_none_or(|c| c.0 != color) {
                commands.entity(child).insert(SvgColor(color));
            }
            // And catch up the node that has already been built. Guarded so a
            // matching colour does not mark `ImageNode` changed every frame.
            if let Some(mut image) = image
                && image.color != color
            {
                image.color = color;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::button::{Button, ButtonSize, ButtonVariant, IconTint, TemperaButton};
    use crate::theme::{ColorPalette, TemperaThemePlugin};

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(TemperaThemePlugin)
            .add_systems(Update, repaint_buttons);
        app
    }

    fn spawn(app: &mut App, variant: ButtonVariant, selected: bool) -> Entity {
        let e = app
            .world_mut()
            .spawn((
                Button,
                TemperaButton,
                variant,
                ButtonSize::Icon,
                Node::default(),
                BackgroundColor(Color::NONE),
                BorderColor::all(Color::NONE),
                Hovered::default(),
            ))
            .id();
        if selected {
            app.world_mut().entity_mut(e).insert(Selected);
        }
        e
    }

    fn bg(app: &App, e: Entity) -> Color {
        app.world().get::<BackgroundColor>(e).unwrap().0
    }

    /// A button with an icon child, in the state `bevy_resvg` leaves it in
    /// *before* the SVG finishes loading: `UiSvg` present, no `ImageNode` yet.
    fn spawn_with_icon(app: &mut App, tint: IconTint) -> (Entity, Entity) {
        let icon = app
            .world_mut()
            .spawn((UiSvg(Handle::default()), Node::default()))
            .id();
        let button = spawn(app, ButtonVariant::Ghost, false);
        app.world_mut()
            .entity_mut(button)
            .insert(tint)
            .add_child(icon);
        (button, icon)
    }

    #[test]
    fn a_tint_reaches_an_icon_node_that_arrives_late() {
        // The failure this exists for: an SVG loads asynchronously, so
        // `bevy_resvg` inserts the `ImageNode` some frames after the button
        // exists. It reads `SvgColor` only at that instant, behind a
        // `Without<ImageNode>` filter, and never again — so a tint that was
        // already written stays on `SvgColor` and the node keeps
        // `Color::default()`, which is black. Multiplied with the glyph on a
        // dark toolbar that is an invisible icon, with nothing logged.
        let mut app = App::new();
        app.add_plugins(TemperaThemePlugin)
            .add_systems(Update, repaint_icon_tints);
        let want = Color::srgb(0.8, 0.8, 0.85);
        let (_button, icon) = spawn_with_icon(&mut app, IconTint::new(want, Color::WHITE));

        // Frames pass with no `ImageNode` — the tint lands on `SvgColor`.
        app.update();
        assert_eq!(
            app.world().get::<SvgColor>(icon).map(|c| c.0),
            Some(want),
            "the declaration never reached the icon"
        );

        // Now the asset lands and `bevy_resvg` builds the node. Its seed
        // colour is whatever it read at that moment; this reproduces the
        // case where that is the default rather than the wanted tint.
        app.world_mut().entity_mut(icon).insert(ImageNode {
            image: Handle::default(),
            color: Color::default(),
            ..default()
        });
        app.update();

        assert_eq!(
            app.world().get::<ImageNode>(icon).map(|i| i.color),
            Some(want),
            "the icon node kept its seed colour after the tint was known"
        );
    }

    #[test]
    fn an_icon_tint_follows_the_pointer() {
        let mut app = App::new();
        app.add_plugins(TemperaThemePlugin)
            .add_systems(Update, repaint_icon_tints);
        let resting = Color::srgb(0.5, 0.5, 0.5);
        let hover = Color::WHITE;
        let (button, icon) = spawn_with_icon(&mut app, IconTint::new(resting, hover));
        app.world_mut().entity_mut(icon).insert(ImageNode {
            image: Handle::default(),
            color: Color::default(),
            ..default()
        });
        app.update();
        assert_eq!(
            app.world().get::<ImageNode>(icon).map(|i| i.color),
            Some(resting)
        );

        app.world_mut().entity_mut(button).insert(Hovered(true));
        app.update();
        assert_eq!(
            app.world().get::<ImageNode>(icon).map(|i| i.color),
            Some(hover),
            "a hovered ghost button must recolour its glyph"
        );
    }

    #[test]
    fn selecting_a_button_changes_its_fill_without_anyone_writing_a_colour() {
        // The whole point of the marker. dawai's icon buttons carried an
        // `IconHover { idle, hover }` of *resolved colours*, so every surface
        // with a selection had to recompute both and write them back as state
        // changed — which also gave `BackgroundColor` two writers.
        let mut app = app();
        let idle = spawn(&mut app, ButtonVariant::Ghost, false);
        let picked = spawn(&mut app, ButtonVariant::Ghost, true);
        app.update();

        assert_ne!(bg(&app, idle), bg(&app, picked));
        assert_eq!(
            bg(&app, idle),
            Color::NONE,
            "a ghost button rests invisible"
        );
    }

    #[test]
    fn selection_survives_a_palette_swap() {
        // The failure this replaces: dawai's toolbar wrote `srgba(1,1,1,0.12)`
        // for its active tab, so a recoloured theme could never reach it.
        let mut app = app();
        let picked = spawn(&mut app, ButtonVariant::Ghost, true);
        app.update();
        let before = bg(&app, picked);

        app.world_mut().resource_mut::<ColorPalette>().muted = Color::srgb(0.9, 0.1, 0.4);
        app.update();

        assert_ne!(
            bg(&app, picked),
            before,
            "the selected fill follows the theme"
        );
    }

    /// Rest, hover and press must be three distinguishable fills — in both
    /// shipped themes.
    ///
    /// This is the property the `hover`/`pressed` pair exists to hold, and
    /// neither of the two obvious implementations holds it everywhere. The
    /// old one (`lighten` for hover, `darken` for press) always moved hover
    /// toward white, so on the light theme a hovered button drifted into the
    /// page. Reversing press instead of extending it fails the other way: a
    /// press step *toward* the surface has nowhere to go for a fill already
    /// near it, and `secondary` on the light theme lands exactly on the page
    /// colour.
    ///
    /// `Secondary` is the variant under test because it is the one with a
    /// resting fill close to the light theme's background — the case both
    /// wrong answers break on. `Ghost` would pass either way.
    #[test]
    fn rest_hover_and_press_are_three_different_fills_in_both_themes() {
        for palette in [ColorPalette::dark(), ColorPalette::light()] {
            let mut app = app();
            app.insert_resource(palette.clone());
            let e = spawn(&mut app, ButtonVariant::Secondary, false);

            app.update();
            let resting = bg(&app, e);

            app.world_mut().entity_mut(e).insert(Hovered(true));
            app.update();
            let hovered = bg(&app, e);

            app.world_mut().entity_mut(e).insert(Pressed);
            app.update();
            let held = bg(&app, e);

            assert_ne!(resting, hovered, "hover is invisible");
            assert_ne!(hovered, held, "press is invisible once already hovering");
            for (name, c) in [("resting", resting), ("hovered", hovered), ("held", held)] {
                assert_ne!(
                    c.to_srgba().to_vec3(),
                    palette.background.to_srgba().to_vec3(),
                    "the {name} fill is the page colour — the button vanishes"
                );
            }
        }
    }

    #[test]
    fn a_selected_button_still_responds_to_the_pointer() {
        // Selection sits *below* hover in `resting_or_state`. A selected
        // control that stops reacting to the pointer reads as disabled.
        let mut app = app();
        let e = spawn(&mut app, ButtonVariant::Ghost, true);
        app.update();
        let resting = bg(&app, e);

        app.world_mut().entity_mut(e).insert(Hovered(true));
        app.update();

        assert_ne!(bg(&app, e), resting);
    }

    #[test]
    fn deselecting_returns_the_button_to_rest() {
        // `Changed<T>` does not fire on removal, so a naive implementation
        // leaves the button stuck looking selected.
        let mut app = app();
        let e = spawn(&mut app, ButtonVariant::Ghost, true);
        app.update();
        let chosen = bg(&app, e);

        app.world_mut().entity_mut(e).remove::<Selected>();
        app.update();

        assert_ne!(bg(&app, e), chosen);
        assert_eq!(bg(&app, e), Color::NONE);
    }

    #[test]
    fn a_surfaceless_variant_still_shows_its_selection() {
        // `Bare` and `Link` have no hover fill to hold, so `bg_selected`
        // falls back to `muted`. Without that a selected Bare button is
        // indistinguishable from its neighbours — which is what the variant
        // is *for* until it gets selected.
        let mut app = app();
        for variant in [ButtonVariant::Bare, ButtonVariant::Link] {
            let e = spawn(&mut app, variant, true);
            app.update();
            assert_ne!(bg(&app, e), Color::NONE, "{variant:?} must show selection");
        }
    }

    #[test]
    fn disabled_beats_selected() {
        let mut app = app();
        let e = spawn(&mut app, ButtonVariant::Default, true);
        app.world_mut()
            .entity_mut(e)
            .insert(bevy::ui::InteractionDisabled);
        app.update();

        let plain_selected = spawn(&mut app, ButtonVariant::Default, true);
        app.update();
        assert_ne!(bg(&app, e), bg(&app, plain_selected));
    }
}
