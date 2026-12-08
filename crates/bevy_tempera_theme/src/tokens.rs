//! Colour tokens: the keys [`ColorPalette`] fills [`UiTheme`] under.
//!
//! # One theme, shared with Feathers
//!
//! A token is a [`ThemeToken`], a string key into `bevy_feathers`' [`UiTheme`].
//! A node declares which key paints it with `ThemeBackgroundColor`,
//! `ThemeBorderColor` or `ThemeTextColor`, and Feathers' own systems repaint it
//! when the theme changes: the same components and the same systems paint
//! Feathers' widgets and tempera's.
//!
//! Where a [`ColorPalette`] slot means exactly what a Feathers token means, the
//! constant here *is* the Feathers token, so a palette switch recolours a
//! Feathers widget and a tempera widget alike:
//!
//! | tempera              | Feathers key           |
//! |----------------------|------------------------|
//! | [`BACKGROUND`]       | `feathers.window.bg`   |
//! | [`FOREGROUND`]       | `feathers.text.main`   |
//! | [`MUTED_FOREGROUND`] | `feathers.text.dim`    |
//! | [`RING`]             | `feathers.focus.ring`  |
//!
//! Every other slot lives under `tempera.*`. Feathers' remaining tokens (button
//! and slider fills and so on) are the host's: insert `create_dark_theme()` or
//! your own props, and tempera overlays only the keys above and below on top.
//!
//! State-driven colour (hover, press, checked) is not a function of the palette
//! alone and stays with each widget's own repaint and `Transition` paths. A
//! token names a *resting* colour.

use bevy::prelude::*;
use bevy_feathers::theme::{ThemeProps, UiTheme};
use bevy_feathers::tokens as feathers;

pub use bevy_feathers::theme::ThemeToken;

use crate::ColorPalette;

// Surfaces

/// [`ColorPalette::background`]. Feathers' window background.
pub const BACKGROUND: ThemeToken = feathers::WINDOW_BG;
/// [`ColorPalette::card`].
pub const CARD: ThemeToken = ThemeToken::new_static("tempera.card");
/// [`ColorPalette::popover`].
pub const POPOVER: ThemeToken = ThemeToken::new_static("tempera.popover");

// Foregrounds

/// [`ColorPalette::foreground`]. Feathers' regular text.
pub const FOREGROUND: ThemeToken = feathers::TEXT_MAIN;
/// [`ColorPalette::card_foreground`].
pub const CARD_FOREGROUND: ThemeToken = ThemeToken::new_static("tempera.card.fg");
/// [`ColorPalette::popover_foreground`].
pub const POPOVER_FOREGROUND: ThemeToken = ThemeToken::new_static("tempera.popover.fg");

// Action colours

/// [`ColorPalette::primary`].
pub const PRIMARY: ThemeToken = ThemeToken::new_static("tempera.primary");
/// [`ColorPalette::primary_foreground`].
pub const PRIMARY_FOREGROUND: ThemeToken = ThemeToken::new_static("tempera.primary.fg");
/// [`ColorPalette::secondary`].
pub const SECONDARY: ThemeToken = ThemeToken::new_static("tempera.secondary");
/// [`ColorPalette::secondary_foreground`].
pub const SECONDARY_FOREGROUND: ThemeToken = ThemeToken::new_static("tempera.secondary.fg");
/// [`ColorPalette::muted`].
pub const MUTED: ThemeToken = ThemeToken::new_static("tempera.muted");
/// [`ColorPalette::muted_foreground`]. Feathers' dim text.
pub const MUTED_FOREGROUND: ThemeToken = feathers::TEXT_DIM;
/// [`ColorPalette::accent`].
pub const ACCENT: ThemeToken = ThemeToken::new_static("tempera.accent");
/// [`ColorPalette::accent_foreground`].
pub const ACCENT_FOREGROUND: ThemeToken = ThemeToken::new_static("tempera.accent.fg");
/// [`ColorPalette::destructive`].
pub const DESTRUCTIVE: ThemeToken = ThemeToken::new_static("tempera.destructive");
/// [`ColorPalette::destructive_foreground`].
pub const DESTRUCTIVE_FOREGROUND: ThemeToken = ThemeToken::new_static("tempera.destructive.fg");

// Lines

/// [`ColorPalette::border`].
pub const BORDER: ThemeToken = ThemeToken::new_static("tempera.border");
/// [`ColorPalette::input`].
pub const INPUT: ThemeToken = ThemeToken::new_static("tempera.input");
/// [`ColorPalette::ring`]. Feathers' focus ring.
pub const RING: ThemeToken = feathers::FOCUS_RING;

// States

/// [`ColorPalette::hover`].
pub const HOVER: ThemeToken = ThemeToken::new_static("tempera.hover");
/// [`ColorPalette::focus`].
pub const FOCUS: ThemeToken = ThemeToken::new_static("tempera.focus");

// Modal cover

/// [`ColorPalette::scrim`].
pub const SCRIM: ThemeToken = ThemeToken::new_static("tempera.scrim");

/// Every token paired with the colour `palette` gives it.
#[must_use]
pub fn entries(palette: &ColorPalette) -> [(ThemeToken, Color); 22] {
    [
        (BACKGROUND, palette.background),
        (CARD, palette.card),
        (POPOVER, palette.popover),
        (FOREGROUND, palette.foreground),
        (CARD_FOREGROUND, palette.card_foreground),
        (POPOVER_FOREGROUND, palette.popover_foreground),
        (PRIMARY, palette.primary),
        (PRIMARY_FOREGROUND, palette.primary_foreground),
        (SECONDARY, palette.secondary),
        (SECONDARY_FOREGROUND, palette.secondary_foreground),
        (MUTED, palette.muted),
        (MUTED_FOREGROUND, palette.muted_foreground),
        (ACCENT, palette.accent),
        (ACCENT_FOREGROUND, palette.accent_foreground),
        (DESTRUCTIVE, palette.destructive),
        (DESTRUCTIVE_FOREGROUND, palette.destructive_foreground),
        (BORDER, palette.border),
        (INPUT, palette.input),
        (RING, palette.ring),
        (HOVER, palette.hover),
        (FOCUS, palette.focus),
        (SCRIM, palette.scrim),
    ]
}

/// The shared Feathers keys: tempera's palette sets their base colour but the
/// host theme owns what they point at.
const SHARED: [ThemeToken; 4] = [BACKGROUND, FOREGROUND, MUTED_FOREGROUND, RING];

/// The edits that would bring `theme` in line with `palette`, or `None` if it
/// already is.
///
/// For a shared Feathers key the host already assigns, the palette colour goes
/// into that assignment's semantic token's base colour, and the assignment and
/// the host's contextual overrides stay as they are, so `ThemeContext` shading
/// still applies. Every other key (and a shared key nobody assigned) gets its
/// own semantic token.
///
/// Read-only on purpose: the caller takes `ResMut<UiTheme>` and only writes
/// through it when this returns `Some`, so an unchanged palette never marks the
/// theme changed (which would repaint every themed node).
pub(crate) fn pending(theme: &UiTheme, palette: &ColorPalette) -> Option<ThemeProps> {
    let mut edits = ThemeProps::default();
    for (token, color) in entries(palette) {
        let existing = theme.0.token_assignments.get(&token);
        if let (Some(semantic), true) = (existing, SHARED.contains(&token)) {
            if theme.0.semantic_base.get(semantic) != Some(&color) {
                edits.semantic_base.insert(semantic.clone(), color);
            }
            continue;
        }
        // Our own semantic token, named after the key.
        let own = ThemeProps::new_non_contextual([(token.clone(), color)].into());
        let (semantic, _) = own.semantic_base.iter().next().expect("one entry");
        if existing != own.token_assignments.get(&token) {
            edits
                .token_assignments
                .extend(own.token_assignments.clone());
        }
        if theme.0.semantic_base.get(semantic) != Some(&color) {
            edits.semantic_base.extend(own.semantic_base.clone());
        }
    }
    (!edits.token_assignments.is_empty() || !edits.semantic_base.is_empty()).then_some(edits)
}

/// Merge `edits` into `theme`. A merge, not a replace: a host's other Feathers
/// tokens and contextual overrides survive, and a host theme that pointed one
/// of our own keys elsewhere is overruled, because the palette is the source of
/// truth for them.
pub(crate) fn apply(theme: &mut UiTheme, edits: ThemeProps) {
    theme.0.token_assignments.extend(edits.token_assignments);
    theme.0.semantic_base.extend(edits.semantic_base);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TemperaThemePlugin;
    use bevy_feathers::FeathersCorePlugin;
    use bevy_feathers::theme::{ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor};

    /// The theme layer on a headless app: Feathers' repaint systems come from
    /// `FeathersCorePlugin`, which the host adds.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::asset::AssetPlugin::default())
            .add_plugins(bevy::image::ImagePlugin::default())
            .add_plugins(bevy::text::TextPlugin)
            .add_plugins(bevy::input::InputPlugin)
            .add_plugins(bevy::picking::PickingPlugin)
            .add_plugins(bevy::picking::InteractionPlugin)
            .init_asset::<bevy::shader::Shader>()
            .init_resource::<bevy::ui::UiScale>()
            .add_message::<bevy::window::Ime>()
            .add_plugins((
                bevy::input_focus::InputFocusPlugin,
                bevy::input_focus::InputDispatchPlugin,
                bevy::ui_widgets::UiWidgetsPlugins,
            ))
            .add_plugins(TemperaThemePlugin)
            .add_plugins(FeathersCorePlugin)
            .insert_resource(ColorPalette::dark());
        app.update();
        app
    }

    fn spawn_painted(app: &mut App) -> Entity {
        app.world_mut()
            .spawn((
                // `ThemeTextColor` paints an existing `TextColor`; `Text` brings one.
                TextColor::default(),
                ThemeBackgroundColor(CARD),
                ThemeTextColor(FOREGROUND),
                ThemeBorderColor(BORDER),
            ))
            .id()
    }

    fn colours(app: &App, e: Entity) -> (Color, Color, BorderColor) {
        let w = app.world();
        (
            w.get::<BackgroundColor>(e).unwrap().0,
            w.get::<TextColor>(e).unwrap().0,
            *w.get::<BorderColor>(e).unwrap(),
        )
    }

    #[test]
    fn every_palette_slot_is_a_distinct_token() {
        let tokens: Vec<_> = entries(&ColorPalette::dark())
            .into_iter()
            .map(|(t, _)| t)
            .collect();
        for (i, a) in tokens.iter().enumerate() {
            assert!(!tokens[i + 1..].contains(a), "{a} is used twice");
        }
    }

    #[test]
    fn the_shared_tokens_are_feathers_keys() {
        assert_eq!(BACKGROUND, feathers::WINDOW_BG);
        assert_eq!(FOREGROUND, feathers::TEXT_MAIN);
        assert_eq!(MUTED_FOREGROUND, feathers::TEXT_DIM);
        assert_eq!(RING, feathers::FOCUS_RING);
    }

    #[test]
    fn a_node_is_painted_the_moment_the_token_lands() {
        let mut app = app();
        let e = spawn_painted(&mut app);
        // No `update()`: Feathers' insert observers ran during the spawn flush.
        let dark = ColorPalette::dark();
        let (bg, fg, border) = colours(&app, e);
        assert_eq!(bg, dark.card);
        assert_eq!(fg, dark.foreground);
        assert_eq!(border, BorderColor::all(dark.border));
    }

    #[test]
    fn switching_the_palette_repaints_with_no_other_change() {
        let mut app = app();
        let e = spawn_painted(&mut app);
        app.update();
        app.world_mut().insert_resource(ColorPalette::light());
        app.update();
        let light = ColorPalette::light();
        let (bg, fg, border) = colours(&app, e);
        assert_eq!(bg, light.card);
        assert_eq!(fg, light.foreground);
        assert_eq!(border, BorderColor::all(light.border));
        assert_ne!(light.foreground, ColorPalette::dark().foreground);
    }

    #[test]
    fn a_node_added_after_the_switch_gets_the_current_palette() {
        let mut app = app();
        app.update();
        app.world_mut().insert_resource(ColorPalette::light());
        app.update();
        let e = spawn_painted(&mut app);
        let light = ColorPalette::light();
        let (bg, fg, border) = colours(&app, e);
        assert_eq!(bg, light.card);
        assert_eq!(fg, light.foreground);
        assert_eq!(border, BorderColor::all(light.border));
    }

    #[test]
    fn replacing_the_token_repaints_that_node() {
        let mut app = app();
        let e = spawn_painted(&mut app);
        app.update();
        app.world_mut()
            .entity_mut(e)
            .insert(ThemeBackgroundColor(PRIMARY));
        assert_eq!(colours(&app, e).0, ColorPalette::dark().primary);
    }

    #[test]
    fn replacing_the_host_theme_keeps_the_palette_keys() {
        let mut app = app();
        let e = spawn_painted(&mut app);
        app.update();
        // A host inserting Feathers' own theme after us wipes our keys...
        app.world_mut()
            .insert_resource(UiTheme(ThemeProps::default()));
        // ...and the next frame puts them back before anything repaints.
        app.update();
        assert_eq!(colours(&app, e).0, ColorPalette::dark().card);
    }

    #[test]
    fn shared_keys_keep_the_hosts_assignment_and_contextual_overrides() {
        use bevy_feathers::dark_theme::create_dark_theme;
        use bevy_feathers::theme::SurfaceLevel;
        let mut app = app();
        let host = create_dark_theme();
        let assigned = host.token_assignments[&FOREGROUND].clone();
        let floating = host
            .semantic_overrides
            .get(&SurfaceLevel::Floating)
            .cloned();
        app.world_mut().insert_resource(UiTheme(host));
        app.update();
        let theme = app.world().resource::<UiTheme>();
        let dark = ColorPalette::dark();
        assert_eq!(theme.0.token_assignments[&FOREGROUND], assigned);
        assert_eq!(
            theme.context_color(&FOREGROUND, SurfaceLevel::Base),
            dark.foreground
        );
        assert_eq!(
            theme.0.semantic_overrides.get(&SurfaceLevel::Floating),
            floating.as_ref()
        );
        // A host override for a shared key still wins in its own context.
        let mut host = create_dark_theme();
        host.semantic_overrides
            .entry(SurfaceLevel::Floating)
            .or_default()
            .insert(assigned, Color::WHITE);
        app.world_mut().insert_resource(UiTheme(host));
        app.update();
        let theme = app.world().resource::<UiTheme>();
        assert_eq!(
            theme.context_color(&FOREGROUND, SurfaceLevel::Floating),
            Color::WHITE
        );
        assert_eq!(
            theme.context_color(&FOREGROUND, SurfaceLevel::Base),
            dark.foreground
        );
    }

    #[test]
    fn idle_frames_and_unrelated_palette_writes_dirty_nothing() {
        let mut app = app();
        let e = spawn_painted(&mut app);
        app.update();
        app.update();
        let tick = app.world().read_change_tick();
        let changed = |app: &App| {
            let w = app.world();
            let e = w.entity(e);
            let now = w.read_change_tick();
            let bg = e.get_change_ticks::<BackgroundColor>().unwrap();
            let fg = e.get_change_ticks::<TextColor>().unwrap();
            let bd = e.get_change_ticks::<BorderColor>().unwrap();
            [bg, fg, bd].iter().any(|t| t.is_changed(tick, now))
        };
        app.update();
        app.update();
        assert!(!changed(&app), "an idle frame wrote a colour");

        // The palette resource is touched but no slot moved: no write.
        app.world_mut().insert_resource(ColorPalette::dark());
        app.update();
        assert!(!changed(&app), "an equal palette rewrote a colour");

        // A real change does write.
        app.world_mut().insert_resource(ColorPalette::light());
        app.update();
        assert!(changed(&app), "a real palette change did not repaint");
    }
}
