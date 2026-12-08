#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
//! Design tokens for `bevy_ui`: a generated spacing scale, a palette and a type
//! ramp. Nothing here names a widget; `bevy_tempera` re-exports this crate as
//! `bevy_tempera::theme`.
//!
//! [`ThemeConfig`] is three inputs, a [`Base`], a [`Density`] and a [`TextScale`],
//! and [`ThemeConfig::build`] derives the rest:
//!
//! ```ignore
//! ThemeConfig { base, density, text } -> Result<Tokens, Incoherent>
//! ```
//!
//! [`TemperaThemePlugin`] installs dark-mode defaults (shadcn zinc); override any
//! sub-resource to restyle every widget. [`ColorPalette`] is the source of
//! truth for colour and the plugin publishes it into `bevy_feathers`' [`UiTheme`]
//! under the keys in [`tokens`] (compare-before-write, so an unchanged palette
//! repaints nothing). Feathers' `FeathersCorePlugin`, which the host adds,
//! repaints every node that declares a token with `ThemeBackgroundColor`,
//! `ThemeBorderColor` or `ThemeTextColor`:
//!
//! ```ignore
//! app.add_plugins(TemperaThemePlugin)
//!    .insert_resource(ColorPalette::light());
//! ```
//!
//! # Key types
//!
//! - [`ColorPalette`]: the colours.
//! - [`Spacing`]: generated from the base by a modular scale (see [`Scale`]).
//! - [`Sizing`]: control heights, declared against hit-target floors.
//! - [`Typography`]: a curated type ramp.
//! - [`Metrics`]: a `SystemParam` bundling the geometry buckets.
//!
//! Each token group is its own [`Resource`], so a system reads only what it uses.

use bevy::prelude::*;

mod base;
mod config;
mod contrast;
mod metrics;
mod scale;
mod styled;
mod surface;
pub mod tokens;

pub use base::{Base, Step};
pub use config::{Density, Incoherent, Motion, Sizing, TextScale, ThemeConfig, Tokens};
pub use contrast::{MAX_STEP, contrast_ratio};
pub use metrics::{ControlSize, Metrics};
pub use scale::{ControlHeight, FontSize as TextSize, Gap, Radius, Scale};
pub use styled::{StyledNode, apply_styled_nodes};
pub use surface::{Emphasis, HOVER, PRESS, Reactivity, SELECT, Surface, SurfaceVisuals, visuals};
// Feathers' theme layer, re-exported so a widget names one path for the token
// type and the three components that paint from it.
pub use bevy_feathers::theme::{
    ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor, ThemeToken, UiTheme,
};

// ---------------------------------------------------------------------------
// Plugin
// ---------------------------------------------------------------------------

/// Systems this crate adds, public so a host can order against them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum ThemeSystems {
    /// Rebuilds [`Tokens`], [`Spacing`] and [`Typography`] from [`ThemeConfig`]
    /// (`PreUpdate`, when the config changes). The same sync also runs once in
    /// [`TemperaThemePlugin`]'s `finish`, before `Startup`.
    SyncConfig,
    /// Publishes [`ColorPalette`] into [`UiTheme`] (`PreUpdate`).
    SyncPalette,
}

/// Installs the token resources and keeps them in step with [`ThemeConfig`].
///
/// `ThemeConfig` drives [`Tokens`], [`Spacing`] and [`Typography`]: whenever it
/// changes (or is inserted, before or after this plugin) they are rebuilt from
/// `config.build()`. To restyle, change the config; a hand-edited `Spacing` is
/// overwritten by the next config change. [`ColorPalette`] and [`FontHandle`]
/// are independent: pre-insert them and `init_resource` leaves them alone.
pub struct TemperaThemePlugin;

impl Plugin for TemperaThemePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<config::ThemeConfig>();
        app.register_type::<config::Sizing>();
        app.register_type::<config::Tokens>();
        app.register_type::<FontHandle>();
        app.register_type::<ColorPalette>();
        app.register_type::<Spacing>();
        app.register_type::<Typography>();
        app.register_type::<styled::StyledNode>();
        app.register_type::<base::Base>()
            .register_type::<base::Step>()
            .register_type::<scale::Gap>()
            .register_type::<scale::Radius>()
            .register_type::<scale::ControlHeight>()
            .register_type::<scale::FontSize>()
            .register_type::<scale::Scale>()
            .register_type::<config::Motion>()
            .register_type::<metrics::ControlSize>()
            .register_type::<config::Density>()
            .register_type::<config::TextScale>();
        app.init_resource::<ThemeConfig>()
            .init_resource::<Tokens>()
            .init_resource::<ColorPalette>()
            .init_resource::<Spacing>()
            .init_resource::<Typography>()
            .init_resource::<FontHandle>()
            // Geometry is declared with `StyledNode` and resolved here, so a
            // widget states which theme step a field takes and never
            // recomputes it — one system for every widget, rather than one
            // per widget holding a mutable query per part.
            .add_systems(Update, styled::apply_styled_nodes)
            // `ThemeConfig` is the input; the three token resources are
            // derived from it whenever it changes (insertion included).
            .add_systems(
                PreUpdate,
                sync_tokens_from_config
                    .run_if(resource_changed::<ThemeConfig>)
                    .in_set(ThemeSystems::SyncConfig),
            )
            // `ColorPalette` is the source of truth for the colour tokens;
            // `UiTheme` is derived from it. Feathers' own systems (from
            // `FeathersCorePlugin`, which the host adds) repaint every
            // `Theme*Color` node when `UiTheme` changes.
            .init_resource::<UiTheme>()
            .add_systems(
                PreUpdate,
                sync_ui_theme
                    .run_if(palette_or_theme_changed)
                    .in_set(ThemeSystems::SyncPalette),
            );

        // Fill `UiTheme` now, so a node spawned before the first frame is
        // painted from the palette by Feathers' insert observers.
        sync_ui_theme_now(app.world_mut());
    }

    /// Syncs the tokens from [`ThemeConfig`] once before `Startup`, so systems
    /// that spawn widgets there see the host's config, not the defaults. A
    /// config inserted before or after `add_plugins` is covered, as long as it
    /// is in place before `run`.
    fn finish(&self, app: &mut App) {
        if let Err(err) = app.world_mut().run_system_cached(sync_tokens_from_config) {
            warn!("could not sync ThemeConfig before Startup: {err}");
        }
    }
}

/// Derives [`UiTheme`]'s colour tokens from [`ColorPalette`].
///
/// Runs when the palette changes, and when `UiTheme` is replaced (a host
/// inserting `UiTheme(create_dark_theme())` after us would otherwise wipe the
/// keys). It compares before it writes, so a no-op leaves `UiTheme`'s change
/// tick alone and nothing repaints; the write it does make marks `UiTheme`
/// changed once, and the next run finds nothing stale.
fn sync_ui_theme(palette: Res<ColorPalette>, mut theme: ResMut<UiTheme>) {
    if let Some(fresh) = tokens::pending(&theme, &palette) {
        tokens::apply(&mut theme, fresh);
    }
}

fn palette_or_theme_changed(palette: Res<ColorPalette>, theme: Res<UiTheme>) -> bool {
    palette.is_changed() || theme.is_changed()
}

fn sync_ui_theme_now(world: &mut World) {
    let palette = world.resource::<ColorPalette>().clone();
    let mut theme = world.resource_mut::<UiTheme>();
    if let Some(fresh) = tokens::pending(&theme, &palette) {
        tokens::apply(&mut theme, fresh);
    }
}

/// Rebuilds [`Tokens`], [`Spacing`] and [`Typography`] from [`ThemeConfig`].
///
/// Runs once in [`TemperaThemePlugin::finish`] and again in `PreUpdate`
/// whenever the config changes (its first frame included), so a host
/// that inserted a non-default config before or after [`TemperaThemePlugin`] gets
/// matching tokens. Each resource is compared before it is written, so an
/// unchanged result leaves its change tick alone. A config that is
/// [`Incoherent`] logs a warning and keeps the previous tokens.
fn sync_tokens_from_config(
    config: Res<ThemeConfig>,
    mut tokens: ResMut<Tokens>,
    mut spacing: ResMut<Spacing>,
    mut typography: ResMut<Typography>,
) {
    let built = match config.build() {
        Ok(built) => built,
        Err(err) => {
            warn!("ThemeConfig rejected, keeping the previous tokens: {err}");
            return;
        }
    };
    let new_spacing = Spacing::from_scale(built.scale);
    let new_typography = Typography::from_scale(config.text);
    if *tokens != built {
        *tokens = built;
    }
    if *spacing != new_spacing {
        *spacing = new_spacing;
    }
    if *typography != new_typography {
        *typography = new_typography;
    }
}

// ---------------------------------------------------------------------------
// Font handle
// ---------------------------------------------------------------------------

/// Font handles used for widget text. Two slots: regular and bold.
///
/// `regular = None` falls back to Bevy's built-in default font
/// (covers ASCII; misses ⌘ / ⌫ / arrow glyphs). `bold = None` falls
/// back to `regular` (so widgets that ask for bold text on a regular-
/// only setup just get the regular weight, which is what every
/// existing tempera example does).
///
/// Bevy_text's `TextFont.weight` only takes effect on **variable**
/// font files. To support headline-weight emphasis with regular .otf
/// or .ttf bundles (e.g. Inter-Bold.otf), set `bold` explicitly. The
/// [`Self::text_font_bold`] helper produces a `TextFont` with the
/// bold handle when one is set; widgets that want bold conditionally
/// call this instead of [`Self::text_font`].
#[derive(Resource, Clone, Default, Debug, Reflect)]
#[reflect(Resource)]
pub struct FontHandle {
    /// The regular weight; `None` uses Bevy's default font.
    pub regular: Option<Handle<Font>>,
    /// The bold weight; `None` falls back to `regular`.
    pub bold: Option<Handle<Font>>,
}

impl FontHandle {
    /// New `FontHandle` with only the regular slot filled.
    #[must_use]
    pub fn regular(handle: Handle<Font>) -> Self {
        Self {
            regular: Some(handle),
            bold: None,
        }
    }

    /// New `FontHandle` with both slots filled.
    #[must_use]
    pub fn with_bold(handle: Handle<Font>, bold: Handle<Font>) -> Self {
        Self {
            regular: Some(handle),
            bold: Some(bold),
        }
    }

    /// Build a [`TextFont`] using the regular handle at the given size,
    /// falling back to Bevy's default font if no handle is set.
    #[must_use]
    pub fn text_font(&self, size: f32) -> TextFont {
        let mut tf = TextFont {
            font_size: FontSize::Px(size),
            ..default()
        };
        if let Some(h) = &self.regular {
            tf.font = FontSource::Handle(h.clone());
        }
        tf
    }

    /// Build a bold [`TextFont`] using the bold handle if set, otherwise
    /// the regular handle.
    #[must_use]
    pub fn text_font_bold(&self, size: f32) -> TextFont {
        let mut tf = TextFont {
            font_size: FontSize::Px(size),
            ..default()
        };
        if let Some(h) = &self.bold {
            tf.font = FontSource::Handle(h.clone());
        } else if let Some(h) = &self.regular {
            tf.font = FontSource::Handle(h.clone());
        }
        tf
    }
}

// ---------------------------------------------------------------------------
// Color palette — shadcn naming, bevy `Color`s.
// ---------------------------------------------------------------------------

/// The palette: shadcn zinc naming, one `Color` per role.
#[derive(Resource, Clone, Debug, Reflect)]
#[reflect(Resource)]
pub struct ColorPalette {
    // Surfaces
    /// Page background.
    pub background: Color,
    /// Card surface.
    pub card: Color,
    /// Popover and menu surface.
    pub popover: Color,

    // Foregrounds
    /// Default text.
    pub foreground: Color,
    /// Text on a card.
    pub card_foreground: Color,
    /// Text on a popover.
    pub popover_foreground: Color,

    // Action colors
    /// Primary action fill.
    pub primary: Color,
    /// Text on `primary`.
    pub primary_foreground: Color,
    /// Secondary action fill.
    pub secondary: Color,
    /// Text on `secondary`.
    pub secondary_foreground: Color,
    /// Muted surface (inactive controls, chips).
    pub muted: Color,
    /// Subdued text.
    pub muted_foreground: Color,
    /// Accent fill (selection, hover on toggles).
    pub accent: Color,
    /// Text on `accent`.
    pub accent_foreground: Color,
    /// Destructive action fill.
    pub destructive: Color,
    /// Text on `destructive`.
    pub destructive_foreground: Color,

    // Lines
    /// Hairline borders and dividers.
    pub border: Color,
    /// Input borders.
    pub input: Color,
    /// Focus ring.
    pub ring: Color,

    // States
    /// Hover surface.
    pub hover: Color,
    /// Focus highlight.
    pub focus: Color,

    /// What covers the page while a modal owns it.
    ///
    /// The only token here that is *not* a surface: every other colour above
    /// answers "what is this thing painted", and this one answers "how much
    /// of what is behind it still shows". It is stored alpha-encoded, so a
    /// consumer paints it directly rather than compositing.
    ///
    /// It is a token because it was two hardcoded blacks — `dialog`'s
    /// backdrop at 55% and a never-read `MenuTokens::shadow` at 45% — and a
    /// consumer with its own modal had nothing to read. A scrim is also the
    /// one colour a *light* theme has a real argument about: dimming toward
    /// black is right for both here, but that is a decision the palette
    /// should be allowed to make, and hardcoding it took the choice away.
    pub scrim: Color,
}

impl ColorPalette {
    /// shadcn zinc dark palette.
    #[must_use]
    pub fn dark() -> Self {
        Self {
            background: rgb(9, 9, 11),
            card: rgb(9, 9, 11),
            popover: rgb(17, 17, 20),

            foreground: rgb(250, 250, 250),
            card_foreground: rgb(250, 250, 250),
            popover_foreground: rgb(238, 238, 243),

            primary: rgb(250, 250, 250),
            primary_foreground: rgb(24, 24, 27),
            // secondary / muted / accent follow shadcn v4 dark: muted
            // is mid-grey, accent is a notably lighter grey so
            // selected-vs-hovered toggle items contrast against each
            // other.
            secondary: rgb(64, 64, 67),
            secondary_foreground: rgb(250, 250, 250),
            muted: rgb(64, 64, 67),
            muted_foreground: rgb(161, 161, 170),
            accent: rgb(95, 95, 99),
            accent_foreground: rgb(250, 250, 250),
            destructive: rgb(245, 90, 90),
            destructive_foreground: rgb(250, 250, 250),

            border: Color::srgba(1.0, 1.0, 1.0, 0.08),
            input: rgb(82, 82, 91),
            ring: rgb(212, 212, 216),

            hover: rgb(39, 39, 42),
            focus: rgb(250, 250, 250),

            // The value `dialog` hardcoded, moved rather than retuned.
            scrim: Color::srgba(0.0, 0.0, 0.0, 0.55),
        }
    }

    /// shadcn zinc light palette.
    #[must_use]
    pub fn light() -> Self {
        Self {
            background: rgb(255, 255, 255),
            card: rgb(255, 255, 255),
            popover: rgb(255, 255, 255),

            foreground: rgb(9, 9, 11),
            card_foreground: rgb(9, 9, 11),
            popover_foreground: rgb(9, 9, 11),

            primary: rgb(24, 24, 27),
            primary_foreground: rgb(250, 250, 250),
            secondary: rgb(244, 244, 245),
            secondary_foreground: rgb(24, 24, 27),
            muted: rgb(244, 244, 245),
            muted_foreground: rgb(113, 113, 122),
            accent: rgb(244, 244, 245),
            accent_foreground: rgb(24, 24, 27),
            destructive: rgb(239, 68, 68),
            destructive_foreground: rgb(250, 250, 250),

            border: rgb(228, 228, 231),
            input: rgb(228, 228, 231),
            ring: rgb(24, 24, 27),

            hover: rgb(244, 244, 245),
            focus: rgb(24, 24, 27),

            // Also black, and less of it. A scrim reads as "the page went
            // away", which is a bigger contrast step down from white than
            // from near-black — 0.55 over a light page is oppressive where
            // the same value over a dark one is barely a veil.
            scrim: Color::srgba(0.0, 0.0, 0.0, 0.32),
        }
    }
}

impl Default for ColorPalette {
    fn default() -> Self {
        Self::dark()
    }
}

#[inline]
fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::srgb_u8(r, g, b)
}

// ---------------------------------------------------------------------------
// Spacing scale (xxs..xxl + corner radii) — matches shadcn/Tailwind.
// ---------------------------------------------------------------------------

/// The spacing scale, as flat fields.
///
/// # These are cached, not authored
///
/// Every field here is [`Scale::at`] evaluated at a fixed [`Step`] — see
/// [`Self::from_scale`], which is the definition and the only way the values
/// are produced. They are fields rather than methods because ~17 call sites
/// read them by name today; the generator is the source of truth and this is
/// its cache.
///
/// **Do not assign to a field.** Setting `xs` without setting `sm` breaks the
/// proportionality the scale exists to maintain, and nothing will report it.
/// To change the spacing, change the [`Base`] and rebuild — that is what the
/// generator is for. (The fields will become private once the call sites
/// move to [`Scale::at`]; see PR 3 in the migration.)
#[derive(Resource, Clone, Debug, PartialEq, Reflect)]
#[reflect(Resource)]
pub struct Spacing {
    /// [`Step`] −2.
    pub xxs: f32,
    /// [`Step`] 0 — the base itself.
    pub xs: f32,
    /// [`Step`] 2.
    pub sm: f32,
    /// [`Step`] 4.
    pub md: f32,
    /// [`Step`] 5.
    pub lg: f32,
    /// [`Step`] 6.
    pub xl: f32,
    /// [`Step`] 7.
    pub xxl: f32,

    /// [`Step`] −2.
    pub corner_radius_micro: f32,
    /// [`Step`] 0.
    pub corner_radius_tiny: f32,
    /// [`Step`] 1.
    pub corner_radius_small: f32,
    /// [`Step`] 2.
    pub corner_radius: f32,
    /// [`Step`] 3.
    pub corner_radius_large: f32,
}

impl Spacing {
    /// Evaluate the scale at the steps the named tokens sit on.
    ///
    /// The step assignments are the *only* place the ladder is declared. At
    /// the default base of 4 this reproduces the values tempera has always
    /// shipped — 2/4/8/16/24/32/48 and radii 2/4/6/8/12 — which is the check
    /// that the two-strand scale explains the existing design rather than
    /// replacing it. `radius_small` at 6 is exactly the ×3/2 strand, which
    /// is why that strand has to exist.
    #[must_use]
    pub fn from_scale(scale: Scale) -> Self {
        let at = |n: i8| scale.at(Step::new(n)).get();
        Self {
            xxs: at(-2),
            xs: at(0),
            sm: at(2),
            md: at(4),
            lg: at(5),
            xl: at(6),
            xxl: at(7),
            corner_radius_micro: at(-2),
            corner_radius_tiny: at(0),
            corner_radius_small: at(1),
            corner_radius: at(2),
            corner_radius_large: at(3),
        }
    }
}

impl Default for Spacing {
    fn default() -> Self {
        Self::from_scale(Scale::new(Base::default()))
    }
}

// ---------------------------------------------------------------------------
// Typography scale (xxs..xxl).
// ---------------------------------------------------------------------------

/// The type ramp.
///
/// # Curated, not generated — and correctly so
///
/// Unlike [`Spacing`], these are not computed from a ratio, because type has
/// to survive hinting, x-height and optical size, none of which a ratio
/// models. Every major design system is algorithmic in spacing and hand-picked
/// in type; this is not an inconsistency to fix later.
///
/// (Note also that the 4px grid is near-universally applied to *line-height*
/// rather than to font-size. All 15 Material 3 line-heights divide by 4; the
/// sizes — 57/45/22/14/11 — do not.)
///
/// What [`TextScale`] does is shift the whole ramp by a notch, preserving the
/// hand-picked steps between its entries.
#[derive(Resource, Clone, Debug, PartialEq, Reflect)]
#[reflect(Resource)]
pub struct Typography {
    /// Smallest step.
    pub xxs: f32,
    /// Caption text.
    pub xs: f32,
    /// Secondary text.
    pub sm: f32,
    /// Body text.
    pub base: f32,
    /// Emphasised body text.
    pub lg: f32,
    /// Subheading.
    pub xl: f32,
    /// Heading.
    pub xxl: f32,
}

impl Typography {
    /// The ramp at a given text scale.
    ///
    /// [`TextScale::Medium`] is the ladder tempera has always shipped. The
    /// other two shift every entry by the same signed amount rather than
    /// multiplying, because the gaps between these sizes were chosen by eye
    /// at small sizes where a ratio would round badly (10 × 1.2 = 12, but
    /// 8 × 1.2 = 9.6).
    #[must_use]
    pub fn from_scale(text: TextScale) -> Self {
        // Values match the rendered pixel height egui produces with
        // these same numeric tokens, so tempera widgets look identical
        // to armas widgets when both share a Theme. Bevy_text and
        // egui both interpret `font_size` as logical pixels, but
        // armas-basic uses the slightly smaller scale (sm=12 vs
        // shadcn's 13) — we follow armas to keep dawai parity.
        let medium = Self {
            xxs: 8.0,
            xs: 10.0,
            sm: 12.0,
            base: 14.0,
            lg: 16.0,
            xl: 18.0,
            xxl: 24.0,
        };
        let shift = match text {
            TextScale::Small => -2.0,
            TextScale::Medium => return medium,
            TextScale::Large => 2.0,
        };
        Self {
            xxs: medium.xxs + shift,
            xs: medium.xs + shift,
            sm: medium.sm + shift,
            base: medium.base + shift,
            lg: medium.lg + shift,
            xl: medium.xl + shift,
            xxl: medium.xxl + shift,
        }
    }
}

impl Default for Typography {
    fn default() -> Self {
        Self::from_scale(TextScale::default())
    }
}

// ---------------------------------------------------------------------------
// Reacting to a token change
// ---------------------------------------------------------------------------

/// Run condition: a token resource changed this frame.
///
/// Repaint systems filter their queries on `Changed<Interaction>` so they
/// touch only the widget the pointer moved over — which is right, and which
/// also means a palette swap repaints *nothing* until the user happens to
/// hover each widget in turn. A query filter cannot express "or the theme
/// moved", because that is not a fact about any entity.
///
/// So the systems drop the filter and gate on this instead: they run when a
/// widget's interaction changed **or** when the palette did, and they
/// compare before writing so the unchanged case stays free.
///
/// Deliberately reads only [`ColorPalette`] — the geometry tokens are
/// consumed at spawn and are not repaint inputs. Adding them here would
/// make every hover repaint depend on resources it never reads.
///
/// Public because the styled and settings crates gate their repaints on it,
/// and a host's own repaint system can do the same.
pub fn palette_changed(palette: Res<ColorPalette>) -> bool {
    palette.is_changed()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Records `Spacing::md` as `Startup` saw it.
    #[derive(Resource, Default)]
    struct SeenInStartup(Option<(Tokens, f32)>);

    fn record(tokens: Res<Tokens>, spacing: Res<Spacing>, mut seen: ResMut<SeenInStartup>) {
        seen.0 = Some((*tokens, spacing.md));
    }

    fn non_default_config() -> ThemeConfig {
        ThemeConfig {
            base: Base::EIGHT,
            ..ThemeConfig::default()
        }
    }

    fn startup_sees(config_first: bool) {
        let mut app = App::new();
        if config_first {
            app.insert_resource(non_default_config());
        }
        app.add_plugins(TemperaThemePlugin);
        if !config_first {
            app.insert_resource(non_default_config());
        }
        app.init_resource::<SeenInStartup>()
            .add_systems(Startup, record);
        app.finish();
        app.update();
        let expected = non_default_config().build().unwrap();
        let seen = app.world().resource::<SeenInStartup>().0.unwrap();
        assert_eq!(seen.0, expected);
        assert_eq!(seen.1, Spacing::from_scale(expected.scale).md);
        assert_ne!(seen.1, Spacing::default().md);
    }

    #[test]
    fn startup_sees_a_config_inserted_before_the_plugin() {
        startup_sees(true);
    }

    #[test]
    fn startup_sees_a_config_inserted_after_the_plugin() {
        startup_sees(false);
    }

    #[test]
    fn the_generated_spacing_reproduces_the_shipped_values() {
        // The claim the whole model rests on: the two-strand scale from base
        // 4 *explains* the ladder tempera already had, rather than replacing
        // it. If this fails, either a step assignment in `from_scale` drifted
        // or the generator did — and either way something on screen moved
        // that this PR promised not to move.
        let s = Spacing::default();
        assert_eq!(
            (s.xxs, s.xs, s.sm, s.md, s.lg, s.xl, s.xxl),
            (2.0, 4.0, 8.0, 16.0, 24.0, 32.0, 48.0)
        );
        assert_eq!(
            (
                s.corner_radius_micro,
                s.corner_radius_tiny,
                s.corner_radius_small,
                s.corner_radius,
                s.corner_radius_large,
            ),
            (2.0, 4.0, 6.0, 8.0, 12.0)
        );
    }

    #[test]
    fn the_odd_radius_is_the_second_strand() {
        // `corner_radius_small` is 6, which is not on the doubling strand at
        // all — it is base × 3/2. It is the single clearest piece of evidence
        // that the existing design was already two-stranded, and the reason
        // a one-strand scale could not have been retrofitted here.
        let scale = Scale::new(Base::FOUR);
        assert_eq!(scale.at(Step::new(1)).get(), 6.0);
        assert_eq!(Spacing::default().corner_radius_small, 6.0);
    }

    #[test]
    fn a_coarser_base_scales_the_whole_ladder() {
        // What the model buys: one input moves, everything follows in
        // proportion, and nothing needs re-tuning by hand.
        let s = Spacing::from_scale(Scale::new(Base::EIGHT));
        let four = Spacing::default();
        assert_eq!(s.xs, four.xs * 2.0);
        assert_eq!(s.sm, four.sm * 2.0);
        assert_eq!(s.md, four.md * 2.0);
        assert_eq!(s.corner_radius_small, four.corner_radius_small * 2.0);
    }

    /// A scrim has to actually obscure, in both themes.
    ///
    /// Two failure modes, and a scrim token makes both expressible where two
    /// hardcoded blacks did not. Fully transparent is a modal you can click
    /// straight through visually; fully opaque destroys the context a modal
    /// is supposed to sit *over*, which is the whole reason it is a scrim and
    /// not a page.
    #[test]
    fn a_scrim_obscures_without_erasing() {
        for palette in [ColorPalette::dark(), ColorPalette::light()] {
            let a = palette.scrim.to_srgba().alpha;
            assert!(
                a > 0.15,
                "a scrim at alpha {a} does not read as a dimmed page"
            );
            assert!(
                a < 0.95,
                "a scrim at alpha {a} hides the context the modal sits over"
            );
        }
    }

    /// The light theme dims less than the dark one.
    ///
    /// Not symmetry for its own sake: the same black veil is a bigger
    /// perceptual step down from a white page than from a near-black one, so
    /// matching the numbers would make the light theme's modal oppressive.
    /// This is the decision the two hardcoded blacks could not express, and
    /// the reason a scrim belongs in the palette rather than at a call site.
    #[test]
    fn the_light_theme_needs_a_lighter_hand() {
        let dark = ColorPalette::dark().scrim.to_srgba().alpha;
        let light = ColorPalette::light().scrim.to_srgba().alpha;
        assert!(
            light < dark,
            "light scrim {light} is not lighter than dark {dark}"
        );
    }

    /// The dark theme's scrim is the value `dialog` hardcoded.
    ///
    /// Pinned so the move is provably a move. Retuning it is a visual change
    /// and belongs in its own reviewed diff.
    #[test]
    fn the_dark_scrim_is_the_value_it_replaced() {
        assert_eq!(
            ColorPalette::dark().scrim.to_srgba(),
            Color::srgba(0.0, 0.0, 0.0, 0.55).to_srgba()
        );
    }

    #[test]
    fn the_default_typography_is_unchanged() {
        let t = Typography::default();
        assert_eq!(
            (t.xxs, t.xs, t.sm, t.base, t.lg, t.xl, t.xxl),
            (8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 24.0)
        );
    }

    #[test]
    fn the_text_scale_shifts_the_ramp_and_keeps_its_steps() {
        // A shift, not a multiply — the gaps between these hand-picked sizes
        // are the curation, so they have to survive the move.
        let med = Typography::from_scale(TextScale::Medium);
        let big = Typography::from_scale(TextScale::Large);
        assert_eq!(big.base - med.base, 2.0);
        assert_eq!(big.sm - med.sm, big.lg - med.lg);

        let small = Typography::from_scale(TextScale::Small);
        assert!(small.xxs > 0.0, "no entry may shift to zero or below");
    }

    #[test]
    fn the_theme_plugin_installs_a_coherent_config() {
        let mut app = App::new();
        app.add_plugins(TemperaThemePlugin);
        let tokens = *app.world().resource::<Tokens>();
        let config = *app.world().resource::<ThemeConfig>();
        assert_eq!(tokens.config, config);
        assert_eq!(
            app.world().resource::<Spacing>().xs,
            tokens.scale.at(Step::BASE).get()
        );
    }

    #[test]
    fn a_pre_inserted_config_survives_the_plugin() {
        // `init_resource` is a no-op when the resource is present, which is
        // what lets a host override the theme before adding the plugin. The
        // whole point of a config resource is lost if the plugin stomps it.
        let mut app = App::new();
        let dense = ThemeConfig {
            base: Base::EIGHT,
            density: Density::Compact,
            text: TextScale::Small,
        };
        app.insert_resource(dense).add_plugins(TemperaThemePlugin);
        assert_eq!(*app.world().resource::<ThemeConfig>(), dense);
    }

    fn dense() -> ThemeConfig {
        ThemeConfig {
            base: Base::EIGHT,
            density: Density::Compact,
            text: TextScale::Small,
        }
    }

    fn assert_in_step(app: &App, config: ThemeConfig) {
        let built = config.build().expect("coherent");
        assert_eq!(*app.world().resource::<Tokens>(), built);
        assert_eq!(
            *app.world().resource::<Spacing>(),
            Spacing::from_scale(built.scale)
        );
        assert_eq!(
            *app.world().resource::<Typography>(),
            Typography::from_scale(config.text)
        );
    }

    #[test]
    fn a_config_inserted_before_the_plugin_drives_the_tokens() {
        let mut app = App::new();
        app.insert_resource(dense()).add_plugins(TemperaThemePlugin);
        app.update();
        assert_in_step(&app, dense());
        assert_ne!(*app.world().resource::<Spacing>(), Spacing::default());
    }

    #[test]
    fn a_config_inserted_after_the_plugin_drives_the_tokens() {
        let mut app = App::new();
        app.add_plugins(TemperaThemePlugin);
        app.update();
        app.insert_resource(dense());
        app.update();
        assert_in_step(&app, dense());
    }

    #[test]
    fn a_runtime_change_rebuilds_the_tokens() {
        let mut app = App::new();
        app.add_plugins(TemperaThemePlugin);
        app.update();
        assert_in_step(&app, ThemeConfig::default());

        app.world_mut().resource_mut::<ThemeConfig>().density = Density::Spacious;
        app.update();
        let expected = ThemeConfig {
            density: Density::Spacious,
            ..default()
        };
        assert_in_step(&app, expected);
    }

    #[test]
    fn an_incoherent_config_keeps_the_previous_tokens() {
        let mut app = App::new();
        app.add_plugins(TemperaThemePlugin);
        app.update();
        // A 2px base is too small for any control to hold its text.
        let bad = ThemeConfig {
            base: Base::new(2).unwrap(),
            density: Density::Compact,
            text: TextScale::Large,
        };
        assert!(bad.build().is_err());
        app.insert_resource(bad);
        app.update();
        assert_in_step(&app, ThemeConfig::default());
    }

    #[test]
    fn an_idle_frame_does_not_mark_the_tokens_changed() {
        #[derive(Resource, Default)]
        struct Seen(bool);

        fn watch(
            mut seen: ResMut<Seen>,
            tokens: Res<Tokens>,
            spacing: Res<Spacing>,
            typography: Res<Typography>,
        ) {
            seen.0 |= tokens.is_changed() || spacing.is_changed() || typography.is_changed();
        }

        let mut app = App::new();
        app.insert_resource(dense()).add_plugins(TemperaThemePlugin);
        app.init_resource::<Seen>().add_systems(Last, watch);
        app.update();
        app.update();
        app.world_mut().resource_mut::<Seen>().0 = false;

        app.update();
        assert!(
            !app.world().resource::<Seen>().0,
            "an idle frame wrote a token"
        );

        // Re-writing the same config reruns the system but must not write.
        let same = *app.world().resource::<ThemeConfig>();
        app.insert_resource(same);
        app.update();
        app.world_mut().resource_mut::<Seen>().0 = false;
        app.update();
        assert!(!app.world().resource::<Seen>().0);
    }
}
