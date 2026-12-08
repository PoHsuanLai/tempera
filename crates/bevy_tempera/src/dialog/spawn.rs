use bevy::ecs::system::SystemParam;
use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use bevy::ui_widgets::{ModalDialog, ModalDialogBarrier, RequestClose};
use bevy_resvg::prelude::{SvgAsset, SvgColor, UiSvg};

use super::components::{
    Dialog, DialogBackdrop, DialogCard, DialogClose, DialogContent, DialogTitle, DialogTitleBar,
};
use crate::theme::{
    ColorPalette, ControlSize, FontHandle, Metrics, Step, ThemeBackgroundColor, ThemeBorderColor,
    ThemeTextColor, Typography, tokens,
};

/// Default `GlobalZIndex` for modal dialogs (above tooltips and menus,
/// below toasts). Override per-dialog via [`DialogConfig::z_index`].
pub const DEFAULT_DIALOG_Z: i32 = 2500;

/// Default card width / height — sized for a settings-style modal.
pub const CARD_WIDTH: f32 = 720.0;
/// Default card height.
pub const CARD_HEIGHT: f32 = 480.0;
/// The card's corner radius.
///
/// Step 3 on the spacing scale — 12 at the default base. Kept `pub` because
/// downstream code positions things against the card's corner; the value now
/// comes from the scale rather than from this literal.
pub const CARD_RADIUS: f32 = 12.0;
/// Default card padding; zero, so content runs to the edge.
pub const CARD_PADDING: f32 = 0.0;
/// Title bar height.
///
/// `control_lg` — the declared large control height, which is what a title bar
/// is. This was a bare 44.0 and got hand-copied downstream as one.
pub const TITLE_BAR_HEIGHT: f32 = 44.0;
/// Horizontal padding inside the title bar.
///
/// Step 4 — 16 at the default base. Was 18, which is off the scale and, more
/// to the point, bears no relation to the 12px card radius it sits inside. At
/// 16 the gap between the card's corner and the bar's content is 4, which is
/// `Radius::concentric_inner(12, 4)` — the one relationship in the theme with
/// a proof behind it.
pub const TITLE_BAR_PADDING_X: f32 = 16.0;

/// The slice of theme tokens read by dialog spawn.
#[derive(SystemParam)]
pub struct DialogStyle<'w> {
    /// The colour palette.
    pub palette: Res<'w, ColorPalette>,
    /// Control geometry from the theme.
    pub metrics: Metrics<'w>,
    /// The type ramp.
    pub typography: Res<'w, Typography>,
    /// The font handles.
    pub font: Res<'w, FontHandle>,
}

/// Configuration knobs for a spawned dialog.
///
/// When `closable` is true, the caller **must** supply a `close_icon`
/// — there is no text fallback. The dialog crate doesn't ship its own
/// icon assets; consumers wire their own raster registry (SVG → image
/// handle).
#[derive(Clone, Debug)]
pub struct DialogConfig {
    /// Title bar text; `None` omits the title bar.
    pub title: Option<String>,
    /// Card width in logical pixels.
    pub width: f32,
    /// Card height in logical pixels.
    pub height: f32,
    /// Whether to draw a close button (needs `close_icon`).
    pub closable: bool,
    /// Icon for the close button.
    pub close_icon: Option<Handle<SvgAsset>>,
    /// Start visible (`Visibility::Inherited`) or hidden
    /// (`Visibility::Hidden`). Default: hidden — toggle to inherited
    /// when ready to show.
    pub start_visible: bool,
    /// `GlobalZIndex` assigned to the dialog root.
    pub z_index: i32,
}

impl Default for DialogConfig {
    fn default() -> Self {
        Self {
            title: None,
            width: CARD_WIDTH,
            height: CARD_HEIGHT,
            closable: false,
            close_icon: None,
            start_visible: false,
            z_index: DEFAULT_DIALOG_Z,
        }
    }
}

impl DialogConfig {
    /// A hidden, untitled, non-closable dialog of the default size.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the title.
    #[must_use]
    pub fn title(mut self, t: impl Into<String>) -> Self {
        self.title = Some(t.into());
        self
    }

    /// Sets the card size in logical pixels.
    #[must_use]
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.width = w;
        self.height = h;
        self
    }

    /// Enable the close button, supplying the icon to render inside it.
    /// Calling this implies `closable = true`.
    #[must_use]
    pub fn closable_with_icon(mut self, icon: Handle<SvgAsset>) -> Self {
        self.closable = true;
        self.close_icon = Some(icon);
        self
    }

    /// Sets whether the dialog starts visible.
    #[must_use]
    pub fn start_visible(mut self, v: bool) -> Self {
        self.start_visible = v;
        self
    }

    /// Sets the root's `GlobalZIndex`.
    #[must_use]
    pub fn z_index(mut self, z: i32) -> Self {
        self.z_index = z;
        self
    }
}

/// Entities returned by [`spawn_dialog`]. Parent your custom widgets
/// to `content`. Toggle `root.Visibility` to show / hide.
pub struct DialogParts {
    /// The dialog root: backdrop and card hang off it.
    pub root: Entity,
    /// The full-screen scrim; clicking it dismisses the dialog.
    pub backdrop: Entity,
    /// The card that holds the title bar and your content.
    pub card: Entity,
    /// `Some` only when [`DialogConfig::closable`] is true.
    pub close_button: Option<Entity>,
    /// The flex column inside the card below the title bar. Parent
    /// user content here.
    pub content: Entity,
}

/// Spawn a dialog node tree:
///
/// ```text
/// root (full-screen, GlobalZIndex=Z_DIALOG, picks events)
///   ├── backdrop (full-screen, translucent, click → DialogDismissed)
///   └── card (centered, fixed size, BackgroundColor=palette.card)
///         ├── title row (title text + optional close button)
///         └── content (flex column, scrolls — user parents here)
/// ```
///
/// The dialog **does not auto-hide** on dismissal; consumers react to
/// [`DialogDismissed`](crate::dialog::DialogDismissed) and flip `Visibility` themselves. This keeps
/// dialogs source-of-truth-agnostic (the open flag can live anywhere).
pub fn spawn_dialog(
    commands: &mut Commands,
    style: &DialogStyle,
    cfg: DialogConfig,
) -> DialogParts {
    let visibility = if cfg.start_visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    let root = commands
        .spawn((
            Dialog,
            ModalDialogBarrier,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            visibility,
            GlobalZIndex(cfg.z_index),
            Name::new("bevy_tempera::dialog"),
        ))
        .id();

    let backdrop = commands
        .spawn((
            DialogBackdrop,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            ThemeBackgroundColor(tokens::SCRIM),
            ChildOf(root),
            Name::new("bevy_tempera::dialog::backdrop"),
        ))
        .id();

    let card = commands
        .spawn((
            DialogCard,
            ModalDialog,
            // Focusable, so focus can land on the card itself even when the
            // dialog has no button or input; Escape bubbles up to the barrier.
            bevy::input_focus::tab_navigation::TabIndex(0),
            Node {
                position_type: PositionType::Relative,
                width: Val::Px(cfg.width),
                height: Val::Px(cfg.height),
                flex_direction: FlexDirection::Column,
                border_radius: BorderRadius::all(Val::from(style.metrics.radius(Step::new(3)))),
                border: UiRect::all(Val::Px(1.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            ThemeBackgroundColor(tokens::CARD),
            ThemeBorderColor(tokens::BORDER),
            ChildOf(root),
            Name::new("bevy_tempera::dialog::card"),
        ))
        .id();

    // Title bar — only if a title is set or the dialog is closable.
    let mut close_button: Option<Entity> = None;
    if cfg.title.is_some() || cfg.closable {
        let title_bar = commands
            .spawn((
                DialogTitleBar,
                Node {
                    width: Val::Percent(100.0),
                    height: style.metrics.control(ControlSize::Lg).into(),
                    padding: UiRect::axes(style.metrics.gap(Step::new(4)).into(), Val::Px(0.0)),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    border: UiRect::bottom(Val::Px(1.0)),
                    ..default()
                },
                ThemeBorderColor(tokens::BORDER),
                ChildOf(card),
            ))
            .id();

        if let Some(title) = &cfg.title {
            commands.spawn((
                DialogTitle,
                Text::new(title.clone()),
                style.font.text_font(style.typography.base),
                ThemeTextColor(tokens::FOREGROUND),
                ChildOf(title_bar),
            ));
        } else {
            // Spacer so the close button stays right-aligned.
            commands.spawn((Node::default(), ChildOf(title_bar)));
        }

        if let (true, Some(icon)) = (cfg.closable, cfg.close_icon.clone()) {
            let btn = commands
                .spawn((
                    DialogClose,
                    bevy::ui_widgets::Button,
                    // Step 0 — 4 at the default base. *Not* the card's
                    // radius run through `concentric_inner`, which is what
                    // the design doc names as the example for that rule.
                    // Checked, and it does not apply: the button is centred
                    // in the title bar, not nested in the card's corner, so
                    // there is no offset relating the two. Feeding it the
                    // title padding gives `max(0, 12 - 16)` = a square
                    // button, and the vertical inset gives 1. It is simply a
                    // small radius on a small button.
                    Node {
                        width: Val::Px(22.0),
                        height: Val::Px(22.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(Val::from(
                            style.metrics.radius(Step::BASE),
                        )),
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                    ChildOf(title_bar),
                ))
                .observe(move |on: On<PointerClick>, mut commands: Commands| {
                    commands.trigger(RequestClose { source: on.entity });
                })
                .id();
            commands.spawn((
                UiSvg(icon),
                SvgColor(style.palette.muted_foreground),
                Node {
                    width: Val::Px(12.0),
                    height: Val::Px(12.0),
                    ..default()
                },
                ChildOf(btn),
            ));
            close_button = Some(btn);
        }
    }

    let content = commands
        .spawn((
            DialogContent,
            Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                overflow: Overflow::clip_y(),
                ..default()
            },
            ChildOf(card),
            Name::new("bevy_tempera::dialog::content"),
        ))
        .id();

    DialogParts {
        root,
        backdrop,
        card,
        close_button,
        content,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::TemperaThemePlugin;
    use bevy::ecs::system::SystemState;

    /// The backdrop reads the palette's scrim rather than a colour of its own.
    ///
    /// The first dialog test. Without it the token could be correct and
    /// unused: reverting the call site to the hardcoded black it replaced
    /// would leave every other test in the workspace green, because nothing
    /// else looks at what a backdrop is painted.
    ///
    /// Asserted against the *light* palette specifically. The dark value is
    /// the one the call site used to hardcode, so a stale literal would still
    /// match there — light is where a hardcoded colour and the token disagree.
    #[test]
    fn the_backdrop_is_painted_from_the_palette() {
        let mut app = crate::test_support::host_app();
        app.add_plugins(TemperaThemePlugin)
            .insert_resource(ColorPalette::light());
        // The palette reaches `UiTheme` in `PreUpdate`.
        app.update();

        let world = app.world_mut();
        let mut state: SystemState<(Commands, DialogStyle)> = SystemState::new(world);
        let backdrop = {
            let (mut commands, style) = state.get(world).expect("theme resources present");
            spawn_dialog(&mut commands, &style, DialogConfig::default()).backdrop
        };
        state.apply(world);

        let painted = world.get::<BackgroundColor>(backdrop).unwrap().0;
        let want = world.resource::<ColorPalette>().scrim;
        assert_eq!(
            painted.to_srgba(),
            want.to_srgba(),
            "the backdrop is not reading ColorPalette::scrim"
        );
    }

    /// Every dialog surface follows a theme change.
    ///
    /// The bug this covers: all five values below are written once at spawn,
    /// so a dialog that was open when the user switched theme stayed in the
    /// old one for as long as it lived. For a *settings* dialog that is the
    /// entire time they are choosing a theme — the one dialog where the fault
    /// is guaranteed to be seen.
    ///
    /// Driven through `App::update` rather than by calling the system, so the
    /// run condition is under test too. A repaint that works only when called
    /// by hand is the same bug in a new place.
    #[test]
    fn a_palette_swap_repaints_every_dialog_surface() {
        use super::super::{DialogStylePlugin, DialogTitle, DialogTitleBar};

        // The host's Bevy plugins come from `test_support`; `DialogStylePlugin` adds none.
        // Added here rather than reaching for a bare `TemperaThemePlugin`, because
        // the run condition that gates the repaint is part of what is under
        // test and only the real plugin registers it.
        let mut app = crate::test_support::host_app();
        app.add_plugins(crate::theme::TemperaThemePlugin)
            .add_plugins(DialogStylePlugin)
            .insert_resource(ColorPalette::dark());

        let world = app.world_mut();
        let mut state: SystemState<(Commands, DialogStyle)> = SystemState::new(world);
        let parts = {
            let (mut commands, style) = state.get(world).expect("theme resources present");
            spawn_dialog(
                &mut commands,
                &style,
                DialogConfig {
                    title: Some("Settings".into()),
                    closable: true,
                    ..default()
                },
            )
        };
        state.apply(world);
        app.update();

        // Find the two nodes that have no handle on `DialogParts`.
        let title_bar = app
            .world_mut()
            .query_filtered::<Entity, With<DialogTitleBar>>()
            .single(app.world())
            .expect("a titled dialog has a title bar");
        let title = app
            .world_mut()
            .query_filtered::<Entity, With<DialogTitle>>()
            .single(app.world())
            .expect("a titled dialog has a title");

        app.world_mut().insert_resource(ColorPalette::light());
        app.update();

        let light = ColorPalette::light();
        let w = app.world();
        assert_eq!(
            w.get::<BackgroundColor>(parts.backdrop).unwrap().0,
            light.scrim,
            "the backdrop kept the old theme"
        );
        assert_eq!(
            w.get::<BackgroundColor>(parts.card).unwrap().0,
            light.card,
            "the card kept the old theme"
        );
        assert_eq!(
            *w.get::<BorderColor>(parts.card).unwrap(),
            BorderColor::all(light.border),
            "the card border kept the old theme"
        );
        assert_eq!(
            *w.get::<BorderColor>(title_bar).unwrap(),
            BorderColor::all(light.border),
            "the title rule kept the old theme"
        );
        assert_eq!(
            w.get::<TextColor>(title).unwrap().0,
            light.foreground,
            "the title text kept the old theme"
        );
    }

    /// An untitled dialog has no title row, and repainting must not assume one.
    ///
    /// `title` and `closable` are both optional, so the two marked nodes may
    /// not exist. A `single()` in the system rather than a loop would panic
    /// here — on a dialog shape the crate explicitly supports.
    #[test]
    fn repainting_an_untitled_dialog_touches_only_what_exists() {
        use super::super::DialogStylePlugin;

        // The host's Bevy plugins come from `test_support`; `DialogStylePlugin` adds none.
        // Added here rather than reaching for a bare `TemperaThemePlugin`, because
        // the run condition that gates the repaint is part of what is under
        // test and only the real plugin registers it.
        let mut app = crate::test_support::host_app();
        app.add_plugins(crate::theme::TemperaThemePlugin)
            .add_plugins(DialogStylePlugin)
            .insert_resource(ColorPalette::dark());

        let world = app.world_mut();
        let mut state: SystemState<(Commands, DialogStyle)> = SystemState::new(world);
        let parts = {
            let (mut commands, style) = state.get(world).expect("theme resources present");
            spawn_dialog(
                &mut commands,
                &style,
                DialogConfig {
                    title: None,
                    closable: false,
                    ..default()
                },
            )
        };
        state.apply(world);
        app.update();

        app.world_mut().insert_resource(ColorPalette::light());
        app.update();

        assert_eq!(
            app.world().get::<BackgroundColor>(parts.card).unwrap().0,
            ColorPalette::light().card,
            "an untitled dialog did not repaint"
        );
    }

    /// Every `DialogDismissed` the app saw, in order.
    #[derive(Resource, Default)]
    struct Dismissed(Vec<Entity>);

    /// Escape right after a dialog is shown (spawned hidden, then toggled)
    /// reaches the modal barrier and fires `DialogDismissed`.
    #[test]
    fn escape_dismisses_a_dialog_opened_after_spawn() {
        use super::super::{DialogDismissed, DialogStylePlugin};
        use bevy::input::keyboard::{Key, KeyboardInput};
        use bevy::input_focus::InputFocus;

        let mut app = crate::test_support::host_app();
        app.add_plugins(crate::theme::TemperaThemePlugin)
            .add_plugins(DialogStylePlugin)
            .init_resource::<Dismissed>()
            .add_observer(|on: On<DialogDismissed>, mut d: ResMut<Dismissed>| d.0.push(on.dialog))
            .insert_resource(ColorPalette::dark());

        let world = app.world_mut();
        let mut state: SystemState<(Commands, DialogStyle)> = SystemState::new(world);
        let parts = {
            let (mut commands, style) = state.get(world).expect("theme resources present");
            spawn_dialog(&mut commands, &style, DialogConfig::default())
        };
        state.apply(world);
        app.update();
        app.update();

        app.world_mut()
            .entity_mut(parts.root)
            .insert(Visibility::Inherited);
        app.update();

        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(parts.card),
            "showing a dialog must move focus into it"
        );

        // `WindowPlugin` (in `host_app`) already spawned the primary window.
        let window = app
            .world_mut()
            .query_filtered::<Entity, With<bevy::window::PrimaryWindow>>()
            .single(app.world())
            .expect("one primary window");
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: bevy::input::ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();

        let fired = std::mem::take(&mut app.world_mut().resource_mut::<Dismissed>().0);
        assert_eq!(fired.len(), 1, "Escape did not dismiss the dialog");
        assert_eq!(fired[0], parts.root);
    }

    /// One close-button click is one `DialogDismissed`. `RequestClose`
    /// propagates and the bridge is a global observer, so without stopping
    /// propagation it wrote one message per ancestor hop.
    #[test]
    fn close_button_click_dismisses_exactly_once() {
        use super::super::{DialogDismissed, DialogStylePlugin};
        use bevy::picking::backend::HitData;
        use bevy::picking::pointer::{Location, PointerId};
        use bevy::window::WindowRef;

        let mut app = crate::test_support::host_app();
        app.add_plugins(crate::theme::TemperaThemePlugin)
            .add_plugins(DialogStylePlugin)
            .init_resource::<Dismissed>()
            .add_observer(|on: On<DialogDismissed>, mut d: ResMut<Dismissed>| d.0.push(on.dialog))
            .insert_resource(ColorPalette::dark());

        let world = app.world_mut();
        let mut state: SystemState<(Commands, DialogStyle)> = SystemState::new(world);
        let parts = {
            let (mut commands, style) = state.get(world).expect("theme resources present");
            spawn_dialog(
                &mut commands,
                &style,
                DialogConfig {
                    title: Some("t".into()),
                    closable: true,
                    close_icon: Some(Handle::default()),
                    start_visible: true,
                    ..default()
                },
            )
        };
        state.apply(world);
        app.update();
        app.update();

        let window = app
            .world_mut()
            .query_filtered::<Entity, With<bevy::window::PrimaryWindow>>()
            .single(app.world())
            .expect("one primary window");
        let location = Location {
            target: bevy::camera::NormalizedRenderTarget::Window(
                WindowRef::Entity(window).normalize(Some(window)).unwrap(),
            ),
            position: Vec2::ZERO,
        };
        app.world_mut().trigger(PointerClick {
            entity: parts.close_button.expect("closable"),
            pointer: Pointer::new(PointerId::Mouse, location),
            button: PointerButton::Primary,
            hit: HitData::new(window, 0.0, None, None),
            duration: std::time::Duration::from_millis(10),
            count: 1,
        });
        app.update();

        let fired = std::mem::take(&mut app.world_mut().resource_mut::<Dismissed>().0);
        assert_eq!(fired.len(), 1, "one click fired {} events", fired.len());
        assert_eq!(fired[0], parts.root);
    }
}
