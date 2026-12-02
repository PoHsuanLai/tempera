//! The crate through a real `App`: declared tabs in, a working dialog out.
//!
//! The unit tests cover the value types alone; these exist for the seams —
//! a tab declared after the dialog was built, a body that must hide itself
//! without clobbering its own layout, two dialogs that must not share a
//! selection.

use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use bevy::ui_widgets::{SelectedTab, Tab, TabList, ValueChange};
use bevy_tempera_settings::{
    SettingsBody, SettingsDialog, SettingsOpen, SettingsSelfUpdate, SettingsSidebar, SettingsTab,
    SettingsTabs, SidebarEntry, TabBodies, TabBody, TabId, TabLabel, TabOrder,
    TemperaSettingsPlugin, tab_exists,
};

/// An app with the Bevy plugins the host owns, the theme resources tempera
/// needs and a loaded font, so the build does not park waiting for one.
fn test_app() -> App {
    let mut app = App::new();
    // `TemperaThemePlugin` rather than three hand-rolled `init_resource` calls: the
    // token set grows (it gained `Tokens` and `ThemeConfig` when the theme
    // became a function), and a test that lists the resources by hand goes
    // from green to a `SystemParam` panic the moment a widget reads a new
    // one. The plugin is idempotent, so this composes with whatever the
    // settings plugin already installed.
    // The host supplies Bevy's `ScrollAreaPlugin` (it is in `DefaultPlugins`);
    // `TemperaSettingsPlugin` adds no Bevy plugin and asserts it is there.
    app.add_plugins((
        bevy::ui_widgets::ScrollAreaPlugin,
        TemperaSettingsPlugin,
        bevy_tempera::TemperaThemePlugin,
    ))
    .init_resource::<Assets<Font>>();

    let handle = app
        .world_mut()
        .resource_mut::<Assets<Font>>()
        .reserve_handle();
    app.insert_resource(bevy_tempera::FontHandle {
        regular: Some(handle),
        ..default()
    });
    app
}

fn declare(app: &mut App, id: &str, label: &str, order: i32) -> Entity {
    app.world_mut()
        .spawn((
            SettingsTab,
            TabId::from(id),
            TabLabel::from(label),
            TabOrder(order),
        ))
        .id()
}

fn body_of(app: &mut App, id: &str) -> Option<Entity> {
    let mut q = app.world_mut().query::<(Entity, &TabId, &TabBody)>();
    q.iter(app.world())
        .find(|(_, tab_id, _)| tab_id.as_str() == id)
        .map(|(e, _, _)| e)
}

fn sidebar_ids(app: &mut App) -> Vec<String> {
    let mut q = app.world_mut().query::<&SidebarEntry>();
    q.iter(app.world()).map(|e| e.0.0.clone()).collect()
}

fn display_of(app: &App, entity: Entity) -> Display {
    app.world().get::<Node>(entity).unwrap().display
}

/// The dialog's sidebar and the entry for `id`.
fn entry_of(app: &mut App, id: &str) -> (Entity, Entity) {
    let sidebar = app
        .world_mut()
        .query_filtered::<Entity, With<SettingsSidebar>>()
        .single(app.world())
        .expect("one sidebar");
    let entry = app
        .world_mut()
        .query::<(Entity, &SidebarEntry)>()
        .iter(app.world())
        .find(|(_, e)| e.0.as_str() == id)
        .map(|(e, _)| e)
        .expect("an entry for the tab");
    (sidebar, entry)
}

/// The host choosing a tab, the way a restored session would.
fn select(app: &mut App, id: &str) {
    let (sidebar, entry) = entry_of(app, id);
    app.world_mut()
        .entity_mut(sidebar)
        .insert(SelectedTab(Some(entry)));
}

fn dialog(app: &mut App) -> Entity {
    let mut q = app
        .world_mut()
        .query_filtered::<Entity, With<SettingsDialog>>();
    q.iter(app.world()).next().expect("a dialog was built")
}

#[test]
fn the_body_uses_bevys_scroll_area() {
    let mut app = test_app();
    declare(&mut app, "general", "General", 10);
    app.update();
    app.update();

    let mut q = app
        .world_mut()
        .query_filtered::<Entity, With<SettingsBody>>();
    let body = q.iter(app.world()).next().expect("a body exists");

    assert!(
        app.world()
            .get::<bevy::ui_widgets::ScrollArea>(body)
            .is_some(),
        "SettingsBody carries Bevy's ScrollArea component"
    );
    assert_eq!(
        app.world().get::<Node>(body).unwrap().overflow.y,
        OverflowAxis::Scroll
    );
    assert_eq!(app.world().get::<ScrollPosition>(body).unwrap().0.y, 0.0);
}

#[test]
fn declared_tabs_become_a_sidebar_and_bodies() {
    let mut app = test_app();
    declare(&mut app, "general", "General", 10);
    declare(&mut app, "audio", "Audio", 20);
    app.update();
    app.update();

    assert_eq!(sidebar_ids(&mut app), ["general", "audio"]);
    assert!(body_of(&mut app, "general").is_some());
    assert!(body_of(&mut app, "audio").is_some());
}

#[test]
fn tabs_sort_by_order_not_declaration() {
    // Tabs are declared by whichever crates are present; system order is
    // not a contract a host should have to reason about.
    let mut app = test_app();
    declare(&mut app, "zulu", "Zulu", 10);
    declare(&mut app, "alpha", "Alpha", 20);
    app.update();
    app.update();

    assert_eq!(sidebar_ids(&mut app), ["zulu", "alpha"]);
}

#[test]
fn a_tab_declared_after_the_build_still_appears() {
    // The case an extension hits: it registers on frame 900, long after the
    // dialog settled. A spawn-once build would never see it.
    let mut app = test_app();
    declare(&mut app, "general", "General", 10);
    app.update();
    app.update();
    assert_eq!(sidebar_ids(&mut app).len(), 1);

    declare(&mut app, "late", "Late", 20);
    app.update();

    assert_eq!(sidebar_ids(&mut app), ["general", "late"]);
    assert!(body_of(&mut app, "late").is_some());
}

#[test]
fn a_retired_tab_takes_its_body_and_entry_with_it() {
    let mut app = test_app();
    declare(&mut app, "general", "General", 10);
    let doomed = declare(&mut app, "doomed", "Doomed", 20);
    app.update();
    app.update();

    let body = body_of(&mut app, "doomed").expect("body exists");
    let content = app.world_mut().spawn(ChildOf(body)).id();

    app.world_mut().entity_mut(doomed).despawn();
    app.update();

    assert_eq!(sidebar_ids(&mut app), ["general"]);
    assert!(body_of(&mut app, "doomed").is_none());
    assert!(
        app.world().get_entity(content).is_err(),
        "a dropped tab takes the host's content with it"
    );
}

#[test]
fn only_the_active_tabs_body_takes_part_in_layout() {
    let mut app = test_app();
    declare(&mut app, "general", "General", 10);
    declare(&mut app, "audio", "Audio", 20);
    app.update();
    app.update();

    select(&mut app, "audio");
    app.update();

    let general = body_of(&mut app, "general").unwrap();
    let audio = body_of(&mut app, "audio").unwrap();
    assert_eq!(display_of(&app, audio), Display::Flex);
    assert_eq!(
        display_of(&app, general),
        Display::None,
        "an inactive body must measure zero, not merely be invisible"
    );
}

#[test]
fn switching_tabs_preserves_a_bodys_own_layout() {
    // The bug this replaces: the old implementation inserted a whole new
    // `Node` per tab, silently clobbering any layout a body set for itself.
    // One tab's `Overflow::scroll_y()` was dead after the first switch.
    let mut app = test_app();
    declare(&mut app, "general", "General", 10);
    declare(&mut app, "audio", "Audio", 20);
    app.update();
    app.update();

    let audio = body_of(&mut app, "audio").unwrap();
    app.world_mut().get_mut::<Node>(audio).unwrap().overflow = Overflow::scroll_y();

    select(&mut app, "audio");
    app.update();
    select(&mut app, "general");
    app.update();

    assert_eq!(
        app.world().get::<Node>(audio).unwrap().overflow,
        Overflow::scroll_y(),
        "hiding a tab must not overwrite the layout it set for itself"
    );
}

#[test]
fn content_finds_its_body_by_id() {
    // The inversion the whole crate rests on: a panel in a crate this one
    // has never heard of polls for its body and parents itself in.
    #[derive(Component)]
    struct MyPanel;

    fn spawn_panel(mut commands: Commands, bodies: TabBodies, mine: Query<(), With<MyPanel>>) {
        if !mine.is_empty() {
            return;
        }
        let Some(body) = bodies.get("audio") else {
            return;
        };
        commands.spawn((MyPanel, ChildOf(body)));
    }

    let mut app = test_app();
    app.add_systems(Update, spawn_panel);
    declare(&mut app, "audio", "Audio", 10);
    app.update();
    app.update();
    app.update();

    let body = body_of(&mut app, "audio").unwrap();
    let mut q = app.world_mut().query_filtered::<&ChildOf, With<MyPanel>>();
    let parents: Vec<Entity> = q.iter(app.world()).map(ChildOf::parent).collect();
    assert_eq!(parents, [body]);
}

#[test]
fn a_condition_on_a_missing_tab_never_opens() {
    #[derive(Resource, Default)]
    struct Ran(u32);

    fn count(mut ran: ResMut<Ran>) {
        ran.0 += 1;
    }

    let mut app = test_app();
    app.init_resource::<Ran>()
        .add_systems(Update, count.run_if(tab_exists("nonexistent")));
    declare(&mut app, "general", "General", 10);
    app.update();
    app.update();

    assert_eq!(app.world().resource::<Ran>().0, 0);
}

#[test]
fn open_mirrors_onto_visibility_and_is_never_set_here() {
    let mut app = test_app();
    declare(&mut app, "general", "General", 10);
    app.update();
    app.update();

    let root = dialog(&mut app);
    assert_eq!(
        app.world().get::<Visibility>(root),
        Some(&Visibility::Hidden),
        "a freshly built dialog starts closed"
    );

    app.world_mut().get_mut::<SettingsOpen>(root).unwrap().0 = true;
    app.update();
    assert_eq!(
        app.world().get::<Visibility>(root),
        Some(&Visibility::Inherited)
    );

    // Several frames with nothing touching it: the crate must not decide
    // to open or close on its own.
    for _ in 0..3 {
        app.update();
    }
    assert!(app.world().get::<SettingsOpen>(root).unwrap().0);
}

#[test]
fn two_dialogs_do_not_share_a_selection() {
    // The reason the selection is a component on each dialog's own sidebar
    // and not a resource.
    let mut app = test_app();
    declare(&mut app, "general", "General", 10);
    declare(&mut app, "audio", "Audio", 20);
    app.update();
    app.update();

    let first = dialog(&mut app);
    // A second dialog, as a host with a per-project settings window builds:
    // its own sidebar, with its own "general" entry selected.
    let second = app
        .world_mut()
        .spawn((SettingsDialog, SettingsOpen(false)))
        .id();
    let second_sidebar = app
        .world_mut()
        .spawn((SettingsSidebar, ChildOf(second)))
        .id();
    let second_entry = app
        .world_mut()
        .spawn((
            SidebarEntry(TabId::from("general")),
            ChildOf(second_sidebar),
        ))
        .id();
    app.world_mut()
        .entity_mut(second_sidebar)
        .insert(SelectedTab(Some(second_entry)));

    let (first_sidebar, audio) = {
        let (sidebar, entry) = entry_of_in(&mut app, first, "audio");
        (sidebar, entry)
    };
    app.world_mut()
        .entity_mut(first_sidebar)
        .insert(SelectedTab(Some(audio)));
    app.update();

    let mut state: SystemState<SettingsTabs> = SystemState::new(app.world_mut());
    let tabs = state.get(app.world()).unwrap();
    assert!(tabs.is_selected(first, "audio"));
    assert!(
        tabs.is_selected(second, "general"),
        "the second dialog keeps its own selection"
    );
}

/// The sidebar and entry for `id` inside `dialog`.
fn entry_of_in(app: &mut App, dialog: Entity, id: &str) -> (Entity, Entity) {
    let mut state: SystemState<(
        Query<&Children>,
        Query<&SidebarEntry>,
        Query<(), With<SettingsSidebar>>,
    )> = SystemState::new(app.world_mut());
    let (children, entries, sidebars) = state.get(app.world()).unwrap();
    let sidebar = children
        .iter_descendants(dialog)
        .find(|e| sidebars.contains(*e))
        .expect("the dialog has a sidebar");
    let entry = children
        .iter_descendants(sidebar)
        .find(|e| entries.get(*e).is_ok_and(|entry| entry.0.as_str() == id))
        .expect("an entry for the tab");
    (sidebar, entry)
}

#[test]
fn a_sidebar_entry_is_a_bevy_tab_in_a_vertical_tab_list() {
    use bevy::ui::auto_directional_navigation::AutoDirectionalNavigation;
    use bevy::ui_widgets::{ControlOrientation, TabActivation};

    let mut app = test_app();
    declare(&mut app, "general", "General", 10);
    app.update();
    app.update();

    let (sidebar, entry) = entry_of(&mut app, "general");
    let list = app.world().get::<TabList>(sidebar).expect("a TabList");
    assert_eq!(list.orientation, ControlOrientation::Vertical);
    assert_eq!(list.activation, TabActivation::Automatic);
    assert!(app.world().get::<Tab>(entry).is_some());
    assert!(
        app.world()
            .get::<AutoDirectionalNavigation>(entry)
            .is_some(),
        "entries take part in directional navigation"
    );
}

fn propose(app: &mut App, sidebar: Entity, entry: Entity) {
    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: sidebar,
        value: Some(entry),
        is_final: true,
    });
    app.update();
}

#[test]
fn a_selection_proposal_is_applied_by_the_scoped_self_update() {
    let mut app = test_app();
    declare(&mut app, "general", "General", 10);
    declare(&mut app, "audio", "Audio", 20);
    app.update();
    app.update();

    let (sidebar, audio) = entry_of(&mut app, "audio");
    propose(&mut app, sidebar, audio);

    assert_eq!(
        app.world().get::<SelectedTab>(sidebar).unwrap().0,
        Some(audio)
    );
    let body = body_of(&mut app, "audio").unwrap();
    assert_eq!(display_of(&app, body), Display::Flex);
}

#[test]
fn the_self_update_touches_no_other_tab_list() {
    // Bevy's `tablist_self_update` as a global observer would stamp every
    // `TabList` in the app. This one is attached to the sidebar entity only.
    let mut app = test_app();
    declare(&mut app, "general", "General", 10);
    app.update();
    app.update();

    let other = app.world_mut().spawn(TabList::default()).id();
    let child = app.world_mut().spawn((Tab, ChildOf(other))).id();
    propose(&mut app, other, child);

    assert_eq!(
        app.world().get::<SelectedTab>(other).unwrap().0,
        None,
        "a TabList the settings plugin does not own is left to its owner"
    );
}

#[test]
fn a_host_can_opt_out_of_the_self_update_and_decide_itself() {
    let mut app = test_app();
    app.insert_resource(SettingsSelfUpdate(false));
    declare(&mut app, "general", "General", 10);
    declare(&mut app, "audio", "Audio", 20);
    app.update();
    app.update();

    let (sidebar, audio) = entry_of(&mut app, "audio");
    propose(&mut app, sidebar, audio);
    assert_eq!(
        app.world().get::<SelectedTab>(sidebar).unwrap().0,
        None,
        "the sidebar proposed; nothing applied it"
    );

    // The host decides, and the dialog follows.
    select(&mut app, "audio");
    app.update();
    let body = body_of(&mut app, "audio").unwrap();
    assert_eq!(display_of(&app, body), Display::Flex);
}

#[test]
fn the_opt_out_holds_when_the_host_also_adds_the_global_self_update() {
    // `TemperaSelfUpdatePlugin` registers a *global* `tablist_self_update`.
    // It must not override a host that opted the settings sidebar out.
    let mut app = test_app();
    app.add_plugins(bevy_tempera::TemperaSelfUpdatePlugin);
    app.insert_resource(SettingsSelfUpdate(false));
    declare(&mut app, "general", "General", 10);
    declare(&mut app, "audio", "Audio", 20);
    app.update();
    app.update();

    let (sidebar, audio) = entry_of(&mut app, "audio");
    propose(&mut app, sidebar, audio);
    assert_eq!(
        app.world().get::<SelectedTab>(sidebar).unwrap().0,
        None,
        "the global self-update applied a sidebar that opted out"
    );
}

#[test]
fn a_redeclared_selected_tab_is_selected_again() {
    // The selection is an entity (`SelectedTab`), and the tab's entry is despawned
    // with its declaration. Re-declaring the same id must bring the selection back
    // rather than leave it on a dead entity with no body showing.
    let mut app = test_app();
    declare(&mut app, "general", "General", 10);
    let audio = declare(&mut app, "audio", "Audio", 20);
    app.update();
    app.update();
    select(&mut app, "audio");
    app.update();

    app.world_mut().entity_mut(audio).despawn();
    app.update();
    app.update();
    assert_eq!(sidebar_ids(&mut app), ["general"]);

    declare(&mut app, "audio", "Audio", 20);
    app.update();
    app.update();
    app.update();

    let (sidebar, entry) = entry_of(&mut app, "audio");
    assert_eq!(
        app.world().get::<SelectedTab>(sidebar).unwrap().0,
        Some(entry),
        "the selection stayed on the despawned entry"
    );
    let body = body_of(&mut app, "audio").unwrap();
    assert_eq!(display_of(&app, body), Display::Flex);
}

#[test]
fn settings_tabs_selects_by_id_and_ignores_unknown_ids() {
    let mut app = test_app();
    declare(&mut app, "general", "General", 10);
    declare(&mut app, "audio", "Audio", 20);
    app.update();
    app.update();
    let root = dialog(&mut app);

    let mut state: SystemState<(Commands, SettingsTabs)> = SystemState::new(app.world_mut());
    let (mut commands, tabs) = state.get_mut(app.world_mut()).unwrap();
    assert!(
        tabs.selected(root).is_none(),
        "nothing is chosen until a host chooses"
    );
    assert!(tabs.select(&mut commands, root, "audio"));
    assert!(
        !tabs.select(&mut commands, root, "retired"),
        "a saved session naming a dropped tab must not break the dialog"
    );
    state.apply(app.world_mut());
    app.update();

    let mut state: SystemState<SettingsTabs> = SystemState::new(app.world_mut());
    let tabs = state.get(app.world()).unwrap();
    assert_eq!(tabs.selected(root).map(TabId::as_str), Some("audio"));
}

/// The sidebar's own surface follows a theme change.
///
/// Its fill and its dividing rule are written once in `build_settings`, so
/// before this they stayed the old theme's for the life of the dialog — while
/// the tempera dialog *around* them repainted, leaving a light card with a
/// dark gutter down one side.
#[test]
fn a_palette_swap_repaints_the_sidebar_surface() {
    use bevy_tempera::theme::ColorPalette;
    use bevy_tempera_settings::SettingsSidebar;

    let mut app = test_app();
    app.insert_resource(ColorPalette::dark());
    declare(&mut app, "general", "General", 0);
    app.update();
    app.update();

    let sidebar = app
        .world_mut()
        .query_filtered::<Entity, With<SettingsSidebar>>()
        .single(app.world())
        .expect("the dialog builds a sidebar");

    app.world_mut().insert_resource(ColorPalette::light());
    app.update();

    let light = ColorPalette::light();
    assert_eq!(
        app.world().get::<BackgroundColor>(sidebar).unwrap().0,
        light.background,
        "the sidebar fill kept the old theme"
    );
    assert_eq!(
        *app.world().get::<BorderColor>(sidebar).unwrap(),
        BorderColor::all(light.border),
        "the sidebar's dividing rule kept the old theme"
    );
}

/// The *entries* follow a theme change too.
///
/// A separate system from the surface, and separately broken: `repaint_sidebar`
/// returned early unless a tab had been selected or an entry added, so a theme
/// swap left the selected entry painted in the old accent until the user
/// happened to click a different tab.
#[test]
fn a_palette_swap_repaints_the_selected_entry() {
    use bevy_tempera::theme::ColorPalette;

    let mut app = test_app();
    app.insert_resource(ColorPalette::dark());
    declare(&mut app, "general", "General", 0);
    app.update();
    app.update();

    // The crate leaves the selection empty until a host chooses — verified,
    // not assumed — so nothing carries the accent until this is set.
    select(&mut app, "general");
    app.update();

    // The selected entry is the one painted `accent`; the others are NONE.
    let selected = {
        let mut q = app
            .world_mut()
            .query_filtered::<(Entity, &BackgroundColor), With<SidebarEntry>>();
        let dark = ColorPalette::dark();
        q.iter(app.world())
            .find(|(_, bg)| bg.0 == dark.accent)
            .map(|(e, _)| e)
            .expect("one entry is selected and painted with the accent")
    };

    app.world_mut().insert_resource(ColorPalette::light());
    app.update();

    assert_eq!(
        app.world().get::<BackgroundColor>(selected).unwrap().0,
        ColorPalette::light().accent,
        "the selected entry kept the old theme's accent"
    );
}

#[test]
#[should_panic(expected = "TemperaSettingsPlugin requires DefaultPlugins")]
fn the_plugin_names_the_missing_scroll_area_plugin() {
    let mut app = App::new();
    app.add_plugins((TemperaSettingsPlugin, bevy_tempera::TemperaThemePlugin));
    app.finish();
}

#[test]
fn the_scroll_area_plugin_may_come_after_the_settings_plugin() {
    // Checked in `finish`, after every plugin is built, so order is free.
    let mut app = App::new();
    app.add_plugins((TemperaSettingsPlugin, bevy_tempera::TemperaThemePlugin))
        .add_plugins(bevy::ui_widgets::ScrollAreaPlugin);
    app.finish();
}

#[test]
fn settings_types_are_registered_for_reflection() {
    use bevy::ecs::reflect::{ReflectComponent, ReflectResource};
    use bevy_tempera_settings::{SettingsLayout, TabId};
    use std::any::TypeId;

    let app = test_app();
    let registry = app.world().resource::<AppTypeRegistry>().read();
    assert!(
        registry
            .get_type_data::<ReflectComponent>(TypeId::of::<TabId>())
            .is_some()
    );
    assert!(
        registry
            .get_type_data::<ReflectResource>(TypeId::of::<SettingsLayout>())
            .is_some()
    );
}

/// Press `key` with `focused` holding keyboard focus, the way
/// `InputDispatchPlugin` routes a real key press.
fn press_on(app: &mut App, window: Entity, focused: Entity, key: KeyCode) {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
    use bevy::input_focus::FocusedInput;

    app.world_mut().trigger(FocusedInput::new(
        focused,
        KeyboardInput {
            key_code: key,
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        },
        window,
    ));
    // One frame for the proposal's self-update, one for the body to follow.
    app.update();
    app.update();
}

fn selected_entry(app: &App, sidebar: Entity) -> Option<Entity> {
    app.world().get::<SelectedTab>(sidebar).unwrap().0
}

#[test]
fn arrow_keys_on_the_focused_sidebar_move_the_selection_and_the_body() {
    use bevy::input_focus::{FocusCause, InputFocus, InputFocusPlugin};
    use bevy::ui_widgets::TabPlugin;

    let mut app = test_app();
    app.add_plugins((InputFocusPlugin, TabPlugin));
    // Bubbling a `FocusedInput` needs a window to end at.
    let window = app.world_mut().spawn(Window::default()).id();
    declare(&mut app, "general", "General", 10);
    declare(&mut app, "audio", "Audio", 20);
    declare(&mut app, "video", "Video", 30);
    app.update();
    app.update();

    let (sidebar, general) = entry_of(&mut app, "general");
    let (_, audio) = entry_of(&mut app, "audio");
    let (_, video) = entry_of(&mut app, "video");
    select(&mut app, "general");
    app.update();
    assert_eq!(selected_entry(&app, sidebar), Some(general));

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(general, FocusCause::Navigated);

    // Down: selection and focus move together (Automatic activation).
    press_on(&mut app, window, general, KeyCode::ArrowDown);
    assert_eq!(selected_entry(&app, sidebar), Some(audio));
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(audio));
    let (g, a) = (
        body_of(&mut app, "general").unwrap(),
        body_of(&mut app, "audio").unwrap(),
    );
    assert_eq!(display_of(&app, a), Display::Flex);
    assert_eq!(display_of(&app, g), Display::None);

    press_on(&mut app, window, audio, KeyCode::ArrowDown);
    assert_eq!(selected_entry(&app, sidebar), Some(video));
    let v = body_of(&mut app, "video").unwrap();
    assert_eq!(display_of(&app, v), Display::Flex);
    assert_eq!(display_of(&app, a), Display::None);

    // Up walks back.
    press_on(&mut app, window, video, KeyCode::ArrowUp);
    assert_eq!(selected_entry(&app, sidebar), Some(audio));
    assert_eq!(display_of(&app, a), Display::Flex);

    // The sidebar is vertical: Left/Right do nothing.
    press_on(&mut app, window, audio, KeyCode::ArrowRight);
    assert_eq!(selected_entry(&app, sidebar), Some(audio));
}
