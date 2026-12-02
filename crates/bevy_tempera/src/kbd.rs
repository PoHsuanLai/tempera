//! Keyboard-shortcut chips (`Kbd`) — display labels and styled keycap rows.
//!
//! [`KbdChord`] holds the ordered list of display segments to render
//! (e.g. `["⌘", "S"]`). Callers can pass string labels directly (`"⌘S"`,
//! `["⌘", "S"]`), Bevy [`KeyCode`]s (`KeyCode::Escape`), or build via
//! [`KbdChord::from_keys`].

use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::KeyCode;
use bevy::prelude::*;

use crate::theme::{ColorPalette, FontHandle, Step, StyledNode, Typography};

/// Whether a [`KeyCode`] is a modifier key (`Super`, `Shift`, `Alt`, `Control`).
pub fn is_modifier(k: KeyCode) -> bool {
    matches!(
        k,
        KeyCode::SuperLeft
            | KeyCode::SuperRight
            | KeyCode::ShiftLeft
            | KeyCode::ShiftRight
            | KeyCode::AltLeft
            | KeyCode::AltRight
            | KeyCode::ControlLeft
            | KeyCode::ControlRight
    )
}

/// Display text for a [`KeyCode`].
pub fn key_glyph(k: KeyCode) -> String {
    use KeyCode::*;
    let s: &str = match k {
        SuperLeft | SuperRight => "⌘",
        ShiftLeft | ShiftRight => "⇧",
        AltLeft | AltRight => "⌥",
        ControlLeft | ControlRight => "⌃",

        Enter | NumpadEnter => "⏎",
        Backspace => "⌫",
        Delete => "⌦",
        Escape => "⎋",
        Tab => "⇥",
        CapsLock => "⇪",
        ArrowUp => "↑",
        ArrowDown => "↓",
        ArrowLeft => "←",
        ArrowRight => "→",
        PageUp => "⇞",
        PageDown => "⇟",
        Home => "↖",
        End => "↘",
        Space => "␣",

        Comma => ",",
        Period => ".",
        Semicolon => ";",
        Quote => "'",
        Backquote => "`",
        Slash => "/",
        Backslash => "\\",
        Minus => "-",
        Equal => "=",
        BracketLeft => "[",
        BracketRight => "]",

        _ => return strip_key_prefix(format!("{k:?}")),
    };
    s.to_string()
}

fn strip_key_prefix(s: String) -> String {
    if let Some(rest) = s.strip_prefix("Key") {
        return rest.to_string();
    }
    if let Some(rest) = s.strip_prefix("Digit") {
        return rest.to_string();
    }
    s
}

/// Display-ready shortcut segments (e.g. `["⌘", "S"]`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Default)]
pub struct KbdChord(pub Vec<String>);

impl KbdChord {
    /// Empty chord.
    pub fn new() -> Self {
        Self(Vec::new())
    }

    /// Single keycap label.
    pub fn key(k: KeyCode) -> Self {
        Self(vec![key_glyph(k)])
    }

    /// Build from Bevy [`KeyCode`]s, placing modifiers before non-modifier keys.
    pub fn from_keys(keys: impl IntoIterator<Item = KeyCode>) -> Self {
        let collected: Vec<KeyCode> = keys.into_iter().collect();
        let (mods, rest): (Vec<KeyCode>, Vec<KeyCode>) =
            collected.into_iter().partition(|k| is_modifier(*k));
        Self(mods.into_iter().chain(rest).map(key_glyph).collect())
    }

    /// Append a segment label.
    #[must_use]
    pub fn with(mut self, segment: impl Into<String>) -> Self {
        self.0.push(segment.into());
        self
    }

    /// Append a [`KeyCode`] segment.
    #[must_use]
    pub fn with_key(mut self, key: KeyCode) -> Self {
        self.0.push(key_glyph(key));
        self
    }

    /// The chip labels in display order.
    pub fn chips(&self) -> &[String] {
        &self.0
    }
}

impl From<KeyCode> for KbdChord {
    fn from(k: KeyCode) -> Self {
        Self::key(k)
    }
}

impl From<Vec<KeyCode>> for KbdChord {
    fn from(keys: Vec<KeyCode>) -> Self {
        Self::from_keys(keys)
    }
}

impl From<&str> for KbdChord {
    fn from(s: &str) -> Self {
        Self(vec![s.to_owned()])
    }
}

impl From<String> for KbdChord {
    fn from(s: String) -> Self {
        Self(vec![s])
    }
}

impl From<Vec<String>> for KbdChord {
    fn from(chips: Vec<String>) -> Self {
        Self(chips)
    }
}

impl From<&[&str]> for KbdChord {
    fn from(chips: &[&str]) -> Self {
        Self(chips.iter().map(|s| (*s).to_owned()).collect())
    }
}

impl<const N: usize> From<[&str; N]> for KbdChord {
    fn from(chips: [&str; N]) -> Self {
        Self(chips.into_iter().map(str::to_owned).collect())
    }
}

/// The theme slices [`spawn_kbd`] reads.
#[derive(SystemParam)]
pub struct KbdStyle<'w> {
    /// The colour palette.
    pub palette: Res<'w, ColorPalette>,
    /// The type ramp.
    pub typography: Res<'w, Typography>,
    /// The font handles.
    pub font: Res<'w, FontHandle>,
}

/// Spawn an inline row of flat glyph-text segments for a [`KbdChord`].
/// Returns the row entity. Use this when the chord should read as part
/// of the surrounding list-row text (palette / context-menu items) —
/// for the bordered "kbd"-style chip render, use [`spawn_kbd`] instead.
pub fn spawn_chord_inline(
    commands: &mut Commands,
    parent: Entity,
    chord: &KbdChord,
    font: &FontHandle,
    typography: &Typography,
    color: Color,
) -> Entity {
    let row = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(2.0),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::NONE),
            ChildOf(parent),
        ))
        .id();

    for segment in chord.chips() {
        commands.spawn((
            // Marked here rather than by the caller: these are this
            // function's own entities, and a caller that wanted them
            // repainted would otherwise have to reach across the widget
            // boundary to tag children it did not spawn.
            KbdCapText,
            Text::new(segment.clone()),
            font.text_font(typography.xs),
            TextColor(color),
            bevy::picking::Pickable::IGNORE,
            ChildOf(row),
        ));
    }

    row
}

/// What a keycap is painted in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KbdColors {
    /// Cap background.
    pub fill: Color,
    /// Cap border.
    pub border: Color,
    /// Glyph colour.
    pub glyph: Color,
}

impl KbdColors {
    /// Caps on an ordinary surface: `muted` fill, `border`, muted glyph.
    #[must_use]
    pub fn standard(palette: &ColorPalette) -> Self {
        Self {
            fill: palette.muted,
            border: palette.border,
            glyph: palette.muted_foreground,
        }
    }

    /// Caps on an *inverted* surface — a tooltip popup, which paints
    /// `bg-foreground` / `text-background`.
    #[must_use]
    pub fn on_inverted(palette: &ColorPalette) -> Self {
        let mut fill = palette.background;
        fill.set_alpha(0.18);
        let mut border = palette.background;
        border.set_alpha(0.32);
        Self {
            fill,
            border,
            glyph: palette.background,
        }
    }
}

/// Marker for caps whose colours the palette repaint must leave alone.
#[derive(Component, Default, Debug, Reflect)]
#[reflect(Component)]
pub struct KbdCustomColors;

/// Spawn a row of styled chips for a `KbdChord`. Returns the row
/// entity so the caller can re-parent it.
pub fn spawn_kbd(commands: &mut Commands, style: &KbdStyle, chord: impl Into<KbdChord>) -> Entity {
    spawn_kbd_with(
        commands,
        chord,
        KbdSpec {
            colors: KbdColors::standard(&style.palette),
            repaint: Repaint::FollowsPalette,
        },
        &style.font,
        &style.typography,
    )
}

/// Whether the palette repaint owns a cap's colours, or the caller does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repaint {
    /// `repaint_kbd` keeps these caps on the current palette.
    FollowsPalette,
    /// The caller owns them; the repaint leaves them alone.
    CallerOwns,
}

/// What [`spawn_kbd_with`] varies: the cap colours and who keeps them current.
#[derive(Clone, Copy, Debug)]
pub struct KbdSpec {
    /// Fill, border and glyph colours.
    pub colors: KbdColors,
    /// Whether the palette repaint may overwrite `colors`.
    pub repaint: Repaint,
}

/// [`spawn_kbd`] with the colours chosen by the caller.
pub fn spawn_kbd_with(
    commands: &mut Commands,
    chord: impl Into<KbdChord>,
    spec: KbdSpec,
    font: &FontHandle,
    typography: &Typography,
) -> Entity {
    let KbdSpec { colors, repaint } = spec;
    let chord: KbdChord = chord.into();
    let row = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                ..default()
            },
            Name::new("bevy_tempera::kbd"),
        ))
        .id();

    for segment in chord.chips() {
        let mut cap = commands.spawn((
            Node {
                padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            StyledNode::new().min_square(Step::new(5)),
            KbdCap,
            BackgroundColor(colors.fill),
            BorderColor::all(colors.border),
            ChildOf(row),
        ));
        if repaint == Repaint::CallerOwns {
            cap.insert(KbdCustomColors);
        }
        cap.with_children(|parent| {
            let mut glyph = parent.spawn((
                KbdCapText,
                Text::new(segment.clone()),
                font.text_font(typography.xs),
                TextColor(colors.glyph),
                bevy::picking::Pickable::IGNORE,
            ));
            if repaint == Repaint::CallerOwns {
                glyph.insert(KbdCustomColors);
            }
        });
    }

    row
}

/// Marker on one keycap, so its fill and border can be repainted.
#[derive(Component, Default, Debug, Reflect)]
#[reflect(Component)]
pub struct KbdCap;

/// Marker on a keycap's glyph.
#[derive(Component, Default, Debug, Reflect)]
#[reflect(Component)]
pub struct KbdCapText;

type ThemedCaps<'w, 's> = Query<
    'w,
    's,
    (&'static mut BackgroundColor, &'static mut BorderColor),
    (With<KbdCap>, Without<KbdCustomColors>),
>;

type ThemedGlyphs<'w, 's> =
    Query<'w, 's, &'static mut TextColor, (With<KbdCapText>, Without<KbdCustomColors>)>;

fn repaint_kbd(
    palette: Res<crate::theme::ColorPalette>,
    mut caps: ThemedCaps,
    mut glyphs: ThemedGlyphs,
) {
    let border_want = BorderColor::all(palette.border);
    for (mut bg, mut border) in &mut caps {
        if bg.0 != palette.muted {
            bg.0 = palette.muted;
        }
        if *border != border_want {
            *border = border_want;
        }
    }
    for mut color in &mut glyphs {
        if color.0 != palette.muted_foreground {
            color.0 = palette.muted_foreground;
        }
    }
}

/// Adds the kbd styling systems.
pub struct KbdStylePlugin;

impl Plugin for KbdStylePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<KbdCustomColors>();
        app.register_type::<KbdCap>();
        app.register_type::<KbdCapText>();
        app.add_systems(
            Update,
            repaint_kbd
                .run_if(crate::theme::palette_changed)
                .in_set(crate::TemperaSystems::Repaint),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::SystemState;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::asset::AssetPlugin::default())
            .add_plugins(bevy::text::TextPlugin)
            .add_plugins(crate::theme::TemperaThemePlugin)
            .add_plugins(KbdStylePlugin);
        app.update();
        app
    }

    fn caps(app: &mut App, chord: KbdChord) -> Vec<Node> {
        let world = app.world_mut();
        let mut state: SystemState<(Commands, KbdStyle)> = SystemState::new(world);
        let (mut commands, style) = state.get(world).expect("params validate");
        let row = spawn_kbd(&mut commands, &style, chord);
        state.apply(world);
        app.update();

        let world = app.world();
        world
            .get::<Children>(row)
            .expect("the row has caps")
            .iter()
            .map(|cap| world.get::<Node>(cap).expect("a cap has a Node").clone())
            .collect()
    }

    #[test]
    fn from_keys_sorts_modifiers_before_keys() {
        let chord = KbdChord::from_keys([KeyCode::KeyS, KeyCode::SuperLeft]);
        assert_eq!(chord.chips(), ["⌘", "S"]);
    }

    #[test]
    fn punctuation_and_prefix_stripping_work() {
        assert_eq!(key_glyph(KeyCode::KeyS), "S");
        assert_eq!(key_glyph(KeyCode::Digit5), "5");
        assert_eq!(key_glyph(KeyCode::Comma), ",");
        assert_eq!(key_glyph(KeyCode::F13), "F13");
    }

    #[test]
    fn every_cap_shares_one_floor() {
        let mut app = app();
        let narrow = caps(&mut app, KbdChord::from(KeyCode::Comma));
        let wide = caps(&mut app, KbdChord::from(KeyCode::KeyW));

        assert_eq!(
            narrow[0].min_width, wide[0].min_width,
            "two caps disagree on their floor"
        );
        assert_ne!(
            narrow[0].min_width,
            Val::Auto,
            "no floor is set at all, so caps are still content-sized"
        );
    }

    #[test]
    fn a_cap_can_still_outgrow_the_floor() {
        let mut app = app();
        let cap = caps(&mut app, KbdChord::from(KeyCode::Escape));
        assert_eq!(
            cap[0].width,
            Val::Auto,
            "a fixed width would clip a long keycap"
        );
    }

    #[test]
    fn a_glyph_is_centred_in_its_cap() {
        let mut app = app();
        let cap = caps(&mut app, KbdChord::from(KeyCode::Comma));
        assert_eq!(cap[0].justify_content, JustifyContent::Center);
        assert_eq!(cap[0].align_items, AlignItems::Center);
    }
}

#[cfg(test)]
mod shared_style_tests {
    use super::*;
    use bevy::ecs::system::SystemState;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::asset::AssetPlugin::default())
            .add_plugins(bevy::text::TextPlugin)
            .add_plugins(crate::theme::TemperaThemePlugin)
            .add_plugins(KbdStylePlugin);
        app.update();
        app
    }

    fn spawn(app: &mut App, colors_of: fn(&ColorPalette) -> KbdColors, repaint: Repaint) -> Entity {
        let world = app.world_mut();
        let mut state: SystemState<(Commands, KbdStyle)> = SystemState::new(world);
        let (mut commands, style) = state.get(world).expect("params validate");
        let colors = colors_of(&style.palette);
        let font = style.font.clone();
        let typography = style.typography.clone();
        let row = spawn_kbd_with(
            &mut commands,
            KbdChord::from(KeyCode::Comma),
            KbdSpec { colors, repaint },
            &font,
            &typography,
        );
        state.apply(world);
        app.update();
        row
    }

    fn first_cap(app: &App, row: Entity) -> Entity {
        app.world().get::<Children>(row).expect("caps")[0]
    }

    #[test]
    fn an_inverted_cap_has_the_same_geometry_as_a_standard_one() {
        let mut app = app();
        let standard = spawn(&mut app, KbdColors::standard, Repaint::FollowsPalette);
        let inverted = spawn(&mut app, KbdColors::on_inverted, Repaint::CallerOwns);

        let a = app.world().get::<Node>(first_cap(&app, standard)).unwrap();
        let b = app.world().get::<Node>(first_cap(&app, inverted)).unwrap();

        assert_eq!(a.padding, b.padding, "the two caps disagree on padding");
        assert_eq!(a.border, b.border, "the two caps disagree on their border");
        assert_eq!(
            a.min_width, b.min_width,
            "an inverted cap missed the alignment floor"
        );
        assert_eq!(a.border_radius, b.border_radius);
    }

    #[test]
    fn an_inverted_cap_is_painted_differently() {
        let mut app = app();
        let standard = spawn(&mut app, KbdColors::standard, Repaint::FollowsPalette);
        let inverted = spawn(&mut app, KbdColors::on_inverted, Repaint::CallerOwns);

        let a = app
            .world()
            .get::<BackgroundColor>(first_cap(&app, standard))
            .unwrap()
            .0;
        let b = app
            .world()
            .get::<BackgroundColor>(first_cap(&app, inverted))
            .unwrap()
            .0;
        assert_ne!(a, b, "the inverted variant is not actually inverted");
    }

    #[test]
    fn the_repaint_leaves_caller_owned_caps_alone() {
        let mut app = app();
        let row = spawn(&mut app, KbdColors::on_inverted, Repaint::CallerOwns);
        let cap = first_cap(&app, row);
        let before = app.world().get::<BackgroundColor>(cap).unwrap().0;

        app.world_mut().insert_resource(ColorPalette::light());
        app.update();
        app.update();

        assert_eq!(
            app.world().get::<BackgroundColor>(cap).unwrap().0,
            before,
            "the palette repaint clobbered a caller-owned cap"
        );
    }

    #[test]
    fn a_standard_cap_still_follows_the_palette() {
        let mut app = app();
        let row = spawn(&mut app, KbdColors::standard, Repaint::FollowsPalette);
        let cap = first_cap(&app, row);

        app.world_mut().insert_resource(ColorPalette::light());
        app.update();
        app.update();

        assert_eq!(
            app.world().get::<BackgroundColor>(cap).unwrap().0,
            ColorPalette::light().muted,
            "a standard cap stopped following the theme"
        );
    }
}
