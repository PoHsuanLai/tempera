//! Naming a palette slot instead of copying its colour.
//!
//! # The problem
//!
//! A widget that writes `BackgroundColor(palette.card)` at spawn has frozen
//! the palette at that instant. To follow a palette swap it needs a second
//! piece of code — a repaint system — that restates which slot it painted
//! from. Every widget grew one, and each is the same loop with a different
//! field name.
//!
//! # Declare the slot, repaint once
//!
//! This mirrors `bevy_feathers`' `ThemeBackgroundColor` / `ThemeBorderColor` /
//! `ThemeTextColor`, with tempera's names and a closed enum in place of
//! Feathers' string key — tempera has exactly one palette, so a typo is a
//! compile error rather than a fuchsia node:
//!
//! ```ignore
//! commands.spawn((
//!     Node::default(),
//!     ThemeBg(ThemeToken::Card),      // BackgroundColor follows palette.card
//!     ThemeFg(ThemeToken::Foreground) // TextColor follows palette.foreground
//! ));
//! ```
//!
//! The components are immutable and replaced wholesale, so an `On<Insert>`
//! observer paints the first frame (no flash of the default colour) and one
//! system repaints when the palette resource changes.
//!
//! # What this is not for
//!
//! State-driven colour (hover, press, checked) is not a function of the
//! palette alone and stays on the widgets' own repaint and `Transition`
//! paths. A token names a *resting* colour.

use bevy::prelude::*;

use crate::ColorPalette;

/// A named slot of [`ColorPalette`]. One variant per palette field.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Reflect)]
#[reflect(Default, Debug)]
pub enum ThemeToken {
    // Surfaces
    /// [`ColorPalette::background`].
    #[default]
    Background,
    /// [`ColorPalette::card`].
    Card,
    /// [`ColorPalette::popover`].
    Popover,
    // Foregrounds
    /// [`ColorPalette::foreground`].
    Foreground,
    /// [`ColorPalette::card_foreground`].
    CardForeground,
    /// [`ColorPalette::popover_foreground`].
    PopoverForeground,
    // Action colours
    /// [`ColorPalette::primary`].
    Primary,
    /// [`ColorPalette::primary_foreground`].
    PrimaryForeground,
    /// [`ColorPalette::secondary`].
    Secondary,
    /// [`ColorPalette::secondary_foreground`].
    SecondaryForeground,
    /// [`ColorPalette::muted`].
    Muted,
    /// [`ColorPalette::muted_foreground`].
    MutedForeground,
    /// [`ColorPalette::accent`].
    Accent,
    /// [`ColorPalette::accent_foreground`].
    AccentForeground,
    /// [`ColorPalette::destructive`].
    Destructive,
    /// [`ColorPalette::destructive_foreground`].
    DestructiveForeground,
    // Lines
    /// [`ColorPalette::border`].
    Border,
    /// [`ColorPalette::input`].
    Input,
    /// [`ColorPalette::ring`].
    Ring,
    // States
    /// [`ColorPalette::hover`].
    Hover,
    /// [`ColorPalette::focus`].
    Focus,
    // Modal cover
    /// [`ColorPalette::scrim`].
    Scrim,
}

impl ThemeToken {
    /// The colour this token names in `palette`.
    #[must_use]
    pub fn resolve(self, palette: &ColorPalette) -> Color {
        match self {
            Self::Background => palette.background,
            Self::Card => palette.card,
            Self::Popover => palette.popover,
            Self::Foreground => palette.foreground,
            Self::CardForeground => palette.card_foreground,
            Self::PopoverForeground => palette.popover_foreground,
            Self::Primary => palette.primary,
            Self::PrimaryForeground => palette.primary_foreground,
            Self::Secondary => palette.secondary,
            Self::SecondaryForeground => palette.secondary_foreground,
            Self::Muted => palette.muted,
            Self::MutedForeground => palette.muted_foreground,
            Self::Accent => palette.accent,
            Self::AccentForeground => palette.accent_foreground,
            Self::Destructive => palette.destructive,
            Self::DestructiveForeground => palette.destructive_foreground,
            Self::Border => palette.border,
            Self::Input => palette.input,
            Self::Ring => palette.ring,
            Self::Hover => palette.hover,
            Self::Focus => palette.focus,
            Self::Scrim => palette.scrim,
        }
    }
}

/// `BackgroundColor` follows this palette slot.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Default, Reflect)]
#[component(immutable)]
#[require(BackgroundColor)]
#[reflect(Component, Default, Debug)]
pub struct ThemeBg(pub ThemeToken);

/// `TextColor` follows this palette slot.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Default, Reflect)]
#[component(immutable)]
#[require(TextColor)]
#[reflect(Component, Default, Debug)]
pub struct ThemeFg(pub ThemeToken);

/// All four edges of `BorderColor` follow this palette slot.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Default, Reflect)]
#[component(immutable)]
#[require(BorderColor)]
#[reflect(Component, Default, Debug)]
pub struct ThemeBorder(pub ThemeToken);

fn set_bg(bg: &mut Mut<BackgroundColor>, want: Color) {
    if bg.0 != want {
        bg.0 = want;
    }
}

fn set_fg(fg: &mut Mut<TextColor>, want: Color) {
    if fg.0 != want {
        fg.0 = want;
    }
}

fn set_border(border: &mut Mut<BorderColor>, want: Color) {
    let want = BorderColor::all(want);
    if **border != want {
        **border = want;
    }
}

/// Paint a node the instant its token is inserted, so a node spawned after a
/// palette swap never shows the default colour for a frame.
pub(crate) fn paint_bg_on_insert(
    insert: On<Insert<ThemeBg>>,
    palette: Res<ColorPalette>,
    mut nodes: Query<(&ThemeBg, &mut BackgroundColor)>,
) {
    if let Ok((token, mut bg)) = nodes.get_mut(insert.entity) {
        set_bg(&mut bg, token.0.resolve(&palette));
    }
}

pub(crate) fn paint_fg_on_insert(
    insert: On<Insert<ThemeFg>>,
    palette: Res<ColorPalette>,
    mut nodes: Query<(&ThemeFg, &mut TextColor)>,
) {
    if let Ok((token, mut fg)) = nodes.get_mut(insert.entity) {
        set_fg(&mut fg, token.0.resolve(&palette));
    }
}

pub(crate) fn paint_border_on_insert(
    insert: On<Insert<ThemeBorder>>,
    palette: Res<ColorPalette>,
    mut nodes: Query<(&ThemeBorder, &mut BorderColor)>,
) {
    if let Ok((token, mut border)) = nodes.get_mut(insert.entity) {
        set_border(&mut border, token.0.resolve(&palette));
    }
}

/// Repaint every token-painted node when the palette resource changes.
///
/// Gated on [`palette_changed`](crate::palette_changed), so an idle frame
/// never even iterates; and each write compares first, so only nodes whose
/// own slot changed colour are marked changed.
pub fn repaint_theme_tokens(
    palette: Res<ColorPalette>,
    mut bgs: Query<(&ThemeBg, &mut BackgroundColor)>,
    mut fgs: Query<(&ThemeFg, &mut TextColor)>,
    mut borders: Query<(&ThemeBorder, &mut BorderColor)>,
) {
    for (token, mut bg) in &mut bgs {
        set_bg(&mut bg, token.0.resolve(&palette));
    }
    for (token, mut fg) in &mut fgs {
        set_fg(&mut fg, token.0.resolve(&palette));
    }
    for (token, mut border) in &mut borders {
        set_border(&mut border, token.0.resolve(&palette));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TemperaThemePlugin;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(TemperaThemePlugin)
            .insert_resource(ColorPalette::dark());
        app.update();
        app
    }

    fn spawn_painted(app: &mut App) -> Entity {
        app.world_mut()
            .spawn((
                ThemeBg(ThemeToken::Card),
                ThemeFg(ThemeToken::Foreground),
                ThemeBorder(ThemeToken::Border),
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
    fn a_node_is_painted_the_moment_the_token_lands() {
        let mut app = app();
        let e = spawn_painted(&mut app);
        // No `update()` — the insert observer ran during the spawn flush.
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
            .insert(ThemeBg(ThemeToken::Primary));
        assert_eq!(colours(&app, e).0, ColorPalette::dark().primary);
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
            let last = tick;
            let now = w.read_change_tick();
            let bg = e.get_change_ticks::<BackgroundColor>().unwrap();
            let fg = e.get_change_ticks::<TextColor>().unwrap();
            let bd = e.get_change_ticks::<BorderColor>().unwrap();
            [bg, fg, bd].iter().any(|t| t.is_changed(last, now))
        };
        app.update();
        app.update();
        assert!(!changed(&app), "an idle frame wrote a colour");

        // The palette resource is touched but no slot moved: still no write.
        app.world_mut().insert_resource(ColorPalette::dark());
        app.update();
        assert!(!changed(&app), "an equal palette rewrote a colour");

        // A real change does write.
        app.world_mut().insert_resource(ColorPalette::light());
        app.update();
        assert!(changed(&app), "a real palette change did not repaint");
    }
}
