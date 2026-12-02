//! Every widget follows a theme change, including its text.
//!
//! One suite rather than a test per module, because the property is identical
//! across all of them and the interesting failure is *which widget was
//! forgotten* — a question a single table answers and six scattered tests do
//! not.
//!
//! # The bug this exists for
//!
//! A colour written once at spawn cannot follow a palette swap. Eight widgets
//! already gated a repaint on `palette_changed`; these six did not, and the
//! gap was invisible for a long time for one specific reason: most static text
//! is `muted_foreground`, which is mid-grey in both palettes and legible
//! either way. Only `foreground` actually *inverts* — so the first thing to
//! expose it was a settings row in a light theme, where the label went
//! white-on-white and the widget looked empty rather than mistinted.
//!
//! That is why the assertions below deliberately include the `foreground`
//! cases (setting-row label, select display, card title) rather than sampling
//! one colour per widget.

use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use bevy_tempera::theme::{ColorPalette, TemperaThemePlugin, ThemeTextColor};

/// A headless host (input, picking, Feathers) with the theme, starting dark.
fn app() -> App {
    let mut app = super::support::host_app();
    app.add_plugins(TemperaThemePlugin)
        .insert_resource(ColorPalette::dark());
    app
}

/// Swap to light and let the repaint systems run.
fn go_light(app: &mut App) {
    app.update();
    app.world_mut().insert_resource(ColorPalette::light());
    app.update();
}

#[test]
fn a_setting_rows_text_follows_the_theme() {
    use bevy_tempera::setting_row::{
        SettingRowLabel, SettingRowSpec, SettingRowStyle, SettingRowStylePlugin,
        SettingSectionLabel, spawn_section_header, spawn_setting_row,
    };

    let mut app = app();
    app.add_plugins(SettingRowStylePlugin);

    let world = app.world_mut();
    let mut state: SystemState<(Commands, SettingRowStyle)> = SystemState::new(world);
    {
        let (mut commands, style) = state.get(world).expect("theme resources present");
        let root = commands.spawn(Node::default()).id();
        spawn_section_header(&mut commands, &style, root, "THEME");
        spawn_setting_row(
            &mut commands,
            &style,
            root,
            SettingRowSpec::new("Colour theme").description("Applies immediately"),
        );
    }
    state.apply(world);

    go_light(&mut app);

    let light = ColorPalette::light();
    let label = app
        .world_mut()
        .query_filtered::<&TextColor, With<SettingRowLabel>>()
        .single(app.world())
        .expect("the row has a label")
        .0;
    // The one that inverts, and so the one that actually disappeared.
    assert_eq!(label, light.foreground, "the row label kept the old theme");

    let section = app
        .world_mut()
        .query_filtered::<&TextColor, With<SettingSectionLabel>>()
        .single(app.world())
        .expect("the header has a label")
        .0;
    assert_eq!(
        section, light.muted_foreground,
        "the section heading kept the old theme"
    );
}

#[test]
fn a_selects_display_text_follows_the_theme() {
    use bevy_tempera::select::{
        SelectDisplayText, SelectOption, SelectStyle, SelectStylePlugin, spawn_select,
    };

    let mut app = app();
    // A select's behaviour plugin is built on Bevy's menu and popover, and the
    // `ContextMenuStylePlugin` added below registers the messages the shared menu
    // systems read: an unregistered message fails system-param validation
    // rather than reading empty.
    app.add_plugins(bevy_tempera::context_menu::ContextMenuStylePlugin)
        .add_plugins(SelectStylePlugin);

    let world = app.world_mut();
    let mut state: SystemState<(Commands, SelectStyle)> = SystemState::new(world);
    {
        let (mut commands, style) = state.get(world).expect("theme resources present");
        spawn_select(
            &mut commands,
            &style,
            vec![SelectOption {
                id: "dark".into(),
                label: "Dark".into(),
            }],
            "dark",
        );
    }
    state.apply(world);

    go_light(&mut app);

    let display = app
        .world_mut()
        .query_filtered::<&TextColor, With<SelectDisplayText>>()
        .single(app.world())
        .expect("the select shows its value")
        .0;
    assert_eq!(
        display,
        ColorPalette::light().foreground,
        "the select's value went white-on-white"
    );
}

#[test]
fn a_cards_surface_and_title_follow_the_theme() {
    use bevy_tempera::card::{Card, CardStyle, CardStylePlugin, CardTitle, spawn_card};

    let mut app = app();
    app.add_plugins(CardStylePlugin);

    let world = app.world_mut();
    let mut state: SystemState<(Commands, CardStyle)> = SystemState::new(world);
    {
        let (mut commands, style) = state.get(world).expect("theme resources present");
        let root = commands.spawn(Node::default()).id();
        spawn_card(&mut commands, &style, root, "Details", true);
    }
    state.apply(world);

    go_light(&mut app);

    let light = ColorPalette::light();
    let fill = app
        .world_mut()
        .query_filtered::<&BackgroundColor, With<Card>>()
        .single(app.world())
        .expect("one card")
        .0;
    assert_eq!(fill, light.card, "the card fill kept the old theme");

    let title = app
        .world_mut()
        .query_filtered::<&TextColor, With<CardTitle>>()
        .single(app.world())
        .expect("the card has a title")
        .0;
    assert_eq!(title, light.foreground, "the card title kept the old theme");
}

#[test]
fn a_keycap_follows_the_theme() {
    use bevy_tempera::kbd::{KbdCap, KbdCapText, KbdStyle, KbdStylePlugin, spawn_kbd};

    let mut app = app();
    app.add_plugins(KbdStylePlugin);

    let world = app.world_mut();
    let mut state: SystemState<(Commands, KbdStyle)> = SystemState::new(world);
    {
        let (mut commands, style) = state.get(world).expect("theme resources present");
        spawn_kbd(&mut commands, &style, KeyCode::F2);
    }
    state.apply(world);

    go_light(&mut app);

    let light = ColorPalette::light();
    let cap = app
        .world_mut()
        .query_filtered::<&BackgroundColor, With<KbdCap>>()
        .iter(app.world())
        .next()
        .expect("at least one cap")
        .0;
    assert_eq!(cap, light.muted, "the keycap kept the old theme");

    let glyph = app
        .world_mut()
        .query_filtered::<&TextColor, With<KbdCapText>>()
        .iter(app.world())
        .next()
        .expect("a cap has a glyph")
        .0;
    assert_eq!(
        glyph, light.muted_foreground,
        "the keycap glyph kept the old theme"
    );
}

#[test]
fn a_separator_follows_the_theme() {
    use bevy_tempera::separator::{
        Separator, SeparatorAxis, SeparatorStylePlugin, spawn_separator,
    };

    let mut app = app();
    app.add_plugins(SeparatorStylePlugin);

    let world = app.world_mut();
    let mut state: SystemState<Commands> = SystemState::new(world);
    {
        let mut commands = state.get(world).expect("commands available");
        spawn_separator(&mut commands, SeparatorAxis::Horizontal, None);
    }
    state.apply(world);

    go_light(&mut app);

    let rule = app
        .world_mut()
        .query_filtered::<&BackgroundColor, With<Separator>>()
        .single(app.world())
        .expect("one separator")
        .0;
    assert_eq!(
        rule,
        ColorPalette::light().border,
        "the rule kept the old theme"
    );
}

#[test]
fn a_progress_bar_follows_the_theme() {
    use bevy_tempera::progress::{
        Progress, ProgressFill, ProgressStyle, ProgressStylePlugin, spawn_progress,
    };

    let mut app = app();
    app.add_plugins(ProgressStylePlugin);

    let world = app.world_mut();
    let mut state: SystemState<(Commands, ProgressStyle)> = SystemState::new(world);
    {
        let (mut commands, style) = state.get(world).expect("theme resources present");
        spawn_progress(&mut commands, &style, 200.0, 0.5);
    }
    state.apply(world);

    go_light(&mut app);

    let light = ColorPalette::light();
    let track = app
        .world_mut()
        .query_filtered::<&BackgroundColor, (With<Progress>, Without<ProgressFill>)>()
        .single(app.world())
        .expect("one track")
        .0;
    assert_eq!(track, light.muted, "the track kept the old theme");

    let fill = app
        .world_mut()
        .query_filtered::<&BackgroundColor, With<ProgressFill>>()
        .single(app.world())
        .expect("one fill")
        .0;
    assert_eq!(fill, light.primary, "the fill kept the old theme");
}

/// A tooltip is *not* in this suite, and that is a finding rather than an
/// omission.
///
/// It paints five values from the palette at spawn and has no repaint system,
/// which looks identical to the six bugs above. It is not one: the popup is
/// despawned on hover-out and respawned on hover-in, so it never outlives a
/// theme change and always reads a current palette.
///
/// Recorded here rather than left as a gap someone re-derives later — and as
/// an assertion rather than a comment, so that if the lifetime ever changes to
/// a persistent popup this stops being true out loud.
#[test]
fn a_tooltip_popup_does_not_outlive_a_hover() {
    use bevy_tempera::tooltip::TooltipPopup;

    let mut app = app();
    app.add_plugins(bevy_tempera::tooltip::TooltipStylePlugin);
    app.update();

    let popups = app
        .world_mut()
        .query_filtered::<Entity, With<TooltipPopup>>()
        .iter(app.world())
        .count();
    assert_eq!(
        popups, 0,
        "a tooltip exists with nothing hovered, so it can outlive a theme \
         change and needs a repaint system like the widgets above"
    );
}

/// The progress bar's *other* system still works.
///
/// Not a theme test, and it is here because this PR renamed that system. It
/// had no coverage at all, so the rename could have detached it from the
/// schedule and every test above would still have passed — the colours would
/// repaint and the bar would simply never move again.
#[test]
fn a_progress_bars_fill_still_tracks_its_value() {
    use bevy_tempera::progress::{
        ProgressFill, ProgressStyle, ProgressStylePlugin, ProgressValue, spawn_progress,
    };

    let mut app = app();
    app.add_plugins(ProgressStylePlugin);

    let world = app.world_mut();
    let mut state: SystemState<(Commands, ProgressStyle)> = SystemState::new(world);
    let bar = {
        let (mut commands, style) = state.get(world).expect("theme resources present");
        spawn_progress(&mut commands, &style, 200.0, 0.25)
    };
    state.apply(world);
    app.update();

    app.world_mut().entity_mut(bar).insert(ProgressValue(0.75));
    app.update();

    let width = app
        .world_mut()
        .query_filtered::<&Node, With<ProgressFill>>()
        .single(app.world())
        .expect("one fill")
        .width;
    assert_eq!(
        width,
        Val::Percent(75.0),
        "the fill stopped following its value"
    );
}

/// The menu tokens are derived from the palette, not constants.
///
/// Three of them were hardcoded white-alpha lifts — `srgba(1, 1, 1, 0.06)` and
/// friends. On a dark surface that is a subtle highlight; on a light one it is
/// white-on-white, so a hovered menu row and a select's resting fill both
/// disappeared into the background.
///
/// This is the same bug as every other test in this file with one difference
/// that matters: the stale value lives in a **resource**, not on an entity, so
/// no per-entity repaint could ever have fixed it. Every consumer already
/// re-reads the tokens, so correcting the one resource fixes all of them.
#[test]
fn the_menu_tokens_follow_the_palette() {
    use bevy_tempera::prelude::MenuTokens;

    let mut app = app();
    app.add_plugins(bevy_tempera::context_menu::ContextMenuStylePlugin);
    app.update();

    let dark_hover = app.world().resource::<MenuTokens>().item_hover_bg;

    app.world_mut().insert_resource(ColorPalette::light());
    app.update();

    let light = app.world().resource::<MenuTokens>().clone();
    assert_ne!(
        light.item_hover_bg, dark_hover,
        "the hover fill did not follow the theme"
    );

    // The property that makes `step` the right tool rather than a second set
    // of constants: on a light surface the lift must go *darker*, or the row
    // is invisible. A hardcoded white-alpha cannot express that.
    let surface = ColorPalette::light().popover.to_srgba();
    let hover = light.item_hover_bg.to_srgba();
    assert!(
        hover.red < surface.red,
        "on a light menu the hovered row is lighter than the menu itself, \
         so it cannot be seen: {hover:?} vs {surface:?}"
    );

    assert_eq!(
        light.separator,
        ColorPalette::light().border,
        "the separator is not reading the palette's border"
    );
}

#[test]
fn a_dialog_follows_the_theme_and_one_opened_later_starts_in_it() {
    use bevy_tempera::dialog::{
        DialogConfig, DialogStyle, DialogStylePlugin, DialogTitle, DialogTitleBar, spawn_dialog,
    };

    let mut app = app();
    app.init_resource::<bevy::input_focus::InputFocus>()
        .add_plugins(DialogStylePlugin);

    let spawn = |app: &mut App| {
        let world = app.world_mut();
        let mut state: SystemState<(Commands, DialogStyle)> = SystemState::new(world);
        let parts = {
            let (mut commands, style) = state.get(world).expect("theme resources present");
            spawn_dialog(
                &mut commands,
                &style,
                DialogConfig {
                    title: Some("Settings".into()),
                    ..default()
                },
            )
        };
        state.apply(world);
        parts
    };

    let early = spawn(&mut app);
    go_light(&mut app);
    // Opened after the switch: no further update, so only the insert
    // observer can have painted it.
    let late = spawn(&mut app);

    let light = ColorPalette::light();
    for parts in [early, late] {
        let world = app.world();
        assert_eq!(
            world.get::<BackgroundColor>(parts.backdrop).unwrap().0,
            light.scrim
        );
        assert_eq!(
            world.get::<BackgroundColor>(parts.card).unwrap().0,
            light.card
        );
        assert_eq!(
            *world.get::<BorderColor>(parts.card).unwrap(),
            BorderColor::all(light.border)
        );
    }

    // The title bar and title have no handle on `DialogParts`; both dialogs
    // (before and after the switch) must be in the light theme.
    let world = app.world_mut();
    let bars: Vec<Entity> = world
        .query_filtered::<Entity, With<DialogTitleBar>>()
        .iter(world)
        .collect();
    let titles: Vec<Entity> = world
        .query_filtered::<Entity, With<DialogTitle>>()
        .iter(world)
        .collect();
    assert_eq!(bars.len(), 2, "expected one title bar per dialog");
    assert_eq!(titles.len(), 2, "expected one title per dialog");
    for bar in bars {
        assert_eq!(
            *world.get::<BorderColor>(bar).unwrap(),
            BorderColor::all(light.border),
            "a title-bar border kept the old theme"
        );
    }
    for title in titles {
        assert_eq!(
            world.get::<TextColor>(title).unwrap().0,
            light.foreground,
            "a title kept the old theme"
        );
    }
}

/// A Feathers widget and a tempera widget in one app share the palette.
///
/// This is the point of putting the palette in `bevy_feathers`' `UiTheme`:
/// `feathers.text.main` is Feathers' regular text colour (its `label` paints
/// from it) and tempera's `foreground`, so one `ColorPalette` switch must move
/// both, with no host code in between. The tempera button repaints from the
/// palette directly (it has hover and press states); the label is the shared
/// token.
#[test]
fn a_feathers_widget_and_a_tempera_button_follow_the_same_palette() {
    use bevy::scene::WorldSceneExt;
    use bevy_feathers::controls::FeathersButton;
    use bevy_feathers::display::label;
    use bevy_tempera::button::{
        ButtonContent, ButtonStyle, ButtonStylePlugin, ButtonVariant, spawn_button,
    };

    let mut app = app();
    // `DefaultPlugins` has the scene plugin Feathers' widgets are spawned with.
    app.add_plugins(bevy::scene::ScenePlugin)
        .add_plugins(ButtonStylePlugin);

    // Feathers: a button, and a label (painted from `feathers.text.main`) in it.
    let feathers_button = app
        .world_mut()
        .spawn_scene(bevy::scene::bsn! { FeathersButton })
        .unwrap()
        .id();
    let feathers_label = app
        .world_mut()
        .spawn_scene(label("Feathers"))
        .unwrap()
        .insert(ChildOf(feathers_button))
        .id();

    // tempera: a primary button (its fill is the palette's `primary`), and a
    // label on the shared `tokens::FOREGROUND` key.
    let tempera_label = app
        .world_mut()
        .spawn((
            Text::new("tempera"),
            ThemeTextColor(bevy_tempera::theme::tokens::FOREGROUND),
        ))
        .id();
    let world = app.world_mut();
    let mut state: SystemState<(Commands, ButtonStyle)> = SystemState::new(world);
    let tempera_button = {
        let (mut commands, style) = state.get(world).expect("theme resources present");
        spawn_button(
            &mut commands,
            &style,
            ButtonContent::text("tempera"),
            ButtonVariant::Default,
        )
    };
    state.apply(world);

    let feathers_text = |app: &App| app.world().get::<TextColor>(feathers_label).unwrap().0;

    app.update();
    let dark = ColorPalette::dark();
    assert_eq!(feathers_text(&app), dark.foreground);
    let tempera_label_text = |app: &App| app.world().get::<TextColor>(tempera_label).unwrap().0;
    let tempera_fill = |app: &App| {
        app.world()
            .get::<BackgroundColor>(tempera_button)
            .unwrap()
            .0
    };
    assert_eq!(tempera_label_text(&app), feathers_text(&app));
    assert_eq!(tempera_fill(&app), dark.primary);

    go_light(&mut app);
    let light = ColorPalette::light();
    assert_ne!(light.foreground, dark.foreground);
    assert_eq!(
        feathers_text(&app),
        light.foreground,
        "the Feathers label did not follow the palette"
    );
    assert_eq!(
        tempera_label_text(&app),
        light.foreground,
        "the tempera label on the shared token did not follow the palette"
    );
    assert_eq!(
        tempera_fill(&app),
        light.primary,
        "the tempera button did not follow the palette"
    );
}
