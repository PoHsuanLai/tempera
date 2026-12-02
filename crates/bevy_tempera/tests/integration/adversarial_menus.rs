//! Adversarial interaction tests: dialog dismissal, menu stacking, context
//! menu hover/click/outside rules, select and dropdown keyboard focus.

use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::system::SystemState;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick, PointerPress, PointerRelease};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui_widgets::{
    ActiveDescendant, ButtonPlugin, ListBoxPlugin, MenuPopup, ModalDialogPlugin, ValueChange,
};
use bevy_tempera::context_menu::{
    MenuAnchor, MenuItemActivated, MenuItemSpec, MenuRequest, MenuRootMarker, OpenContextMenu,
    OpenSubMenu, TemperaMenuItem,
};
use bevy_tempera::dialog::{
    Dialog, DialogClose, DialogConfig, DialogDismissed, DialogStyle, DialogStylePlugin,
    spawn_dialog,
};
use bevy_tempera::dropdown_menu::{
    DropdownButton, DropdownMenuStylePlugin, DropdownPopup, DropdownStyle, spawn_dropdown,
};
use bevy_tempera::select::{
    OptionId, SelectButton, SelectListBox, SelectOption, SelectPopup, SelectStyle,
    SelectStylePlugin, spawn_select,
};

use super::context_menu_placement::menu_app;

#[derive(Resource, Default)]
struct Dismissed(Vec<Entity>);
#[derive(Resource, Default)]
struct Activated(Vec<String>);
#[derive(Resource, Default)]
struct Proposed(Vec<String>);

fn base() -> App {
    let mut app = menu_app();
    app.add_plugins((
        ButtonPlugin,
        ListBoxPlugin,
        DropdownMenuStylePlugin,
        SelectStylePlugin,
    ));
    app.init_resource::<Activated>().add_observer(
        |on: On<MenuItemActivated>, mut log: ResMut<Activated>| log.0.push(on.id.clone()),
    );
    app.init_resource::<Proposed>().add_observer(
        |on: On<ValueChange<String>>, mut p: ResMut<Proposed>| p.0.push(on.value.clone()),
    );
    app.update();
    app
}

fn pointer() -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1000,
                height: 1000,
            },
            position: Vec2::ZERO,
        },
    )
}
fn hit() -> HitData {
    HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
}
fn frames(app: &mut App, n: usize) {
    for _ in 0..n {
        app.update();
    }
}
fn press(app: &mut App, e: Entity, button: PointerButton) {
    app.world_mut().trigger(PointerPress {
        entity: e,
        pointer: pointer(),
        button,
        hit: hit(),
        count: 1,
    });
    frames(app, 3);
}
/// Press, release, click: what a real primary click produces.
fn click(app: &mut App, e: Entity) {
    press(app, e, PointerButton::Primary);
    app.world_mut().trigger(PointerRelease {
        entity: e,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit(),
    });
    app.world_mut().trigger(PointerClick {
        entity: e,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit(),
        duration: std::time::Duration::from_millis(50),
        count: 1,
    });
    app.update();
}
/// A click that is only the PointerClick (no press frame), for same-frame spam.
fn bare_click(app: &mut App, e: Entity) {
    app.world_mut().trigger(PointerClick {
        entity: e,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit(),
        duration: std::time::Duration::from_millis(50),
        count: 1,
    });
}
fn key_to(app: &mut App, target: Entity, code: KeyCode, logical: Key, repeat: bool) {
    let window = app.world_mut().spawn(Window::default()).id();
    app.world_mut().trigger(FocusedInput::new(
        target,
        KeyboardInput {
            key_code: code,
            logical_key: logical,
            state: ButtonState::Pressed,
            text: None,
            repeat,
            window,
        },
        window,
    ));
    frames(app, 3);
}
/// Dispatch like `InputDispatchPlugin`: to the focused entity, else the window.
fn key(app: &mut App, code: KeyCode, logical: Key) {
    let target = app
        .world()
        .resource::<InputFocus>()
        .get()
        .filter(|e| app.world().get_entity(*e).is_ok());
    let target = target.unwrap_or_else(|| app.world_mut().spawn(Window::default()).id());
    key_to(app, target, code, logical, false);
}
fn count<C: Component>(app: &mut App) -> usize {
    app.world_mut()
        .query_filtered::<(), With<C>>()
        .iter(app.world())
        .count()
}
fn row(app: &mut App, id: &str) -> Entity {
    app.world_mut()
        .query::<(Entity, &TemperaMenuItem)>()
        .iter(app.world())
        .find(|(_, i)| i.id == id)
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("no row `{id}`"))
}
fn show_rows(app: &mut App) {
    let rows: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<TemperaMenuItem>>()
        .iter(app.world())
        .collect();
    for r in rows {
        app.world_mut()
            .entity_mut(r)
            .insert(InheritedVisibility::VISIBLE);
    }
}
fn menu_items() -> Vec<MenuItemSpec> {
    let mut locked = MenuItemSpec::new("locked")
        .label("Locked")
        .children(vec![MenuItemSpec::new("hidden").label("Hidden")]);
    locked.enabled = false;
    let mut off = MenuItemSpec::new("off").label("Off");
    off.enabled = false;
    vec![
        MenuItemSpec::new("rename").label("Rename"),
        MenuItemSpec::new("more")
            .label("More")
            .children(vec![MenuItemSpec::new("copy").label("Copy")]),
        locked,
        off,
    ]
}
fn open_menu(app: &mut App, x: f32, y: f32) {
    app.world_mut()
        .write_message(OpenContextMenu(MenuRequest::new(
            Vec2::new(x, y),
            menu_items(),
        )));
    frames(app, 3);
}
fn hover(app: &mut App, e: Entity, on: bool) {
    app.world_mut().entity_mut(e).insert(Hovered(on));
    frames(app, 5);
}
fn submenu_open(app: &mut App, e: Entity) -> bool {
    app.world()
        .get::<OpenSubMenu>(e)
        .and_then(OpenSubMenu::popup)
        .is_some()
}
fn menus_gone(app: &mut App) -> (usize, usize, usize) {
    (
        count::<MenuPopup>(app),
        count::<MenuAnchor>(app),
        count::<MenuRootMarker>(app),
    )
}

// ------------------------------- T1 dialog ---------------------------------

fn dialog_app() -> (App, Entity, Entity) {
    let mut app = base();
    app.add_plugins((
        ModalDialogPlugin,
        bevy::ui_widgets::DialogPlugin,
        DialogStylePlugin,
    ));
    app.init_resource::<Dismissed>()
        .add_observer(|on: On<DialogDismissed>, mut d: ResMut<Dismissed>| d.0.push(on.dialog));
    let world = app.world_mut();
    let mut state: SystemState<(Commands, DialogStyle)> = SystemState::new(world);
    let parts = {
        let (mut c, style) = state.get(world).unwrap();
        spawn_dialog(
            &mut c,
            &style,
            DialogConfig::new()
                .title("T")
                .closable_with_icon(Handle::default()),
        )
    };
    state.apply(world);
    frames(&mut app, 3);
    (app, parts.root, parts.close_button.expect("closable"))
}

#[test]
fn t1_dialog_close_button_spam_fires_once_per_close_and_survives_hide_and_despawn() {
    // Same frame x3: one DialogDismissed per click.
    let (mut app, root, close) = dialog_app();
    for _ in 0..3 {
        bare_click(&mut app, close);
    }
    frames(&mut app, 2);
    assert_eq!(
        app.world().resource::<Dismissed>().0,
        vec![root; 3],
        "same frame"
    );

    // Across 3 frames, the consumer hides the dialog on the first dismissal.
    let (mut app, root, close) = dialog_app();
    app.add_observer(|on: On<DialogDismissed>, mut v: Query<&mut Visibility>| {
        *v.get_mut(on.dialog).unwrap() = Visibility::Hidden;
    });
    for _ in 0..3 {
        bare_click(&mut app, close);
        app.update();
    }
    assert_eq!(
        app.world().resource::<Dismissed>().0.len(),
        3,
        "one per click, hidden or not"
    );
    assert_eq!(
        *app.world().get::<Visibility>(root).unwrap(),
        Visibility::Hidden
    );

    // Consumer despawns on dismissal: clicks after despawn must not panic.
    let (mut app, root, close) = dialog_app();
    app.add_observer(|on: On<DialogDismissed>, mut c: Commands| c.entity(on.dialog).despawn());
    bare_click(&mut app, close);
    frames(&mut app, 2);
    assert!(app.world().get_entity(root).is_err(), "despawned");
    for _ in 0..2 {
        bare_click(&mut app, close); // dangling target
        app.update();
    }
    assert_eq!(app.world().resource::<Dismissed>().0.len(), 1);
    assert_eq!(count::<DialogClose>(&mut app), 0);
}

// ----------------------- T2 dialog + context menu --------------------------

#[test]
fn t2_escape_closes_the_menu_first_then_the_dialog() {
    let (mut app, root, _close) = dialog_app();
    assert_eq!(count::<Dialog>(&mut app), 1);
    // Dialogs spawn hidden; showing one moves focus into its card, which is
    // where the menu's Escape must hand the focus back to.
    app.world_mut()
        .entity_mut(root)
        .insert(Visibility::Inherited);
    frames(&mut app, 2);
    open_menu(&mut app, 200.0, 300.0);
    assert_eq!(
        count::<MenuAnchor>(&mut app),
        1,
        "menu open above the dialog"
    );

    key(&mut app, KeyCode::Escape, Key::Escape);
    assert_eq!(
        count::<MenuAnchor>(&mut app),
        0,
        "first Escape closes the menu"
    );
    assert!(
        app.world().resource::<Dismissed>().0.is_empty(),
        "dialog untouched by the first Escape"
    );

    key(&mut app, KeyCode::Escape, Key::Escape);
    assert_eq!(
        app.world().resource::<Dismissed>().0.len(),
        1,
        "second Escape dismisses the dialog"
    );
}

// ------------------------------ T3 context menu ----------------------------

#[test]
fn t3_hover_opens_submenu_but_not_a_disabled_one() {
    let mut app = base();
    open_menu(&mut app, 200.0, 300.0);
    let more = row(&mut app, "more");
    hover(&mut app, more, true);
    assert!(submenu_open(&mut app, more), "hover opens the submenu");
    hover(&mut app, more, false);

    let locked = row(&mut app, "locked");
    hover(&mut app, locked, true);
    assert!(
        !submenu_open(&mut app, locked),
        "a disabled row opens nothing"
    );
}

#[test]
fn t3_clicking_a_disabled_row_does_nothing() {
    let mut app = base();
    open_menu(&mut app, 200.0, 300.0);
    for id in ["off", "locked"] {
        let r = row(&mut app, id);
        click(&mut app, r);
        assert!(!submenu_open(&mut app, r), "{id}: nothing opens");
    }
    assert!(
        app.world().resource::<Activated>().0.is_empty(),
        "no MenuItemActivated"
    );
    assert_eq!(count::<MenuAnchor>(&mut app), 1, "menu stays open");
}

#[test]
fn t3_press_outside_closes_every_level_for_both_buttons() {
    for button in [PointerButton::Primary, PointerButton::Secondary] {
        let mut app = base();
        open_menu(&mut app, 200.0, 300.0);
        let more = row(&mut app, "more");
        hover(&mut app, more, true);
        assert!(submenu_open(&mut app, more), "premise: submenu open");
        let outside = app.world_mut().spawn(Node::default()).id();
        press(&mut app, outside, button);
        frames(&mut app, 3);
        assert_eq!(
            menus_gone(&mut app),
            (0, 0, 0),
            "{button:?}: all levels closed"
        );
    }
}

// ------------------------------ T4 reopen churn ----------------------------

#[test]
fn t4_open_close_reopen_ten_times_leaves_no_orphans() {
    let mut app = base();
    for i in 0..10 {
        open_menu(&mut app, 100.0 + i as f32 * 10.0, 200.0);
        if i % 2 == 0 {
            let more = row(&mut app, "more");
            hover(&mut app, more, true);
        }
        if i % 3 == 0 {
            key(&mut app, KeyCode::Escape, Key::Escape);
        } else {
            let outside = app.world_mut().spawn(Node::default()).id();
            press(&mut app, outside, PointerButton::Primary);
            app.world_mut().despawn(outside);
        }
        // Reopen immediately, one frame only, next iteration.
    }
    frames(&mut app, 10);
    assert_eq!(
        menus_gone(&mut app),
        (0, 0, 0),
        "(MenuPopup, MenuAnchor, MenuRootMarker)"
    );
}

// ------------------------------ T5 select ----------------------------------

fn select_app() -> (App, Entity, Entity) {
    let mut app = base();
    let world = app.world_mut();
    let mut state: SystemState<(Commands, SelectStyle)> = SystemState::new(world);
    let select = {
        let (mut c, style) = state.get(world).unwrap();
        let opts = ["a", "b", "c"]
            .into_iter()
            .map(|id| SelectOption {
                id: id.into(),
                label: id.to_uppercase(),
            })
            .collect();
        spawn_select(&mut c, &style, opts, "b")
    };
    state.apply(world);
    {
        let mut n = app.world_mut().get_mut::<Node>(select).unwrap();
        n.position_type = PositionType::Absolute;
        n.left = Val::Px(200.0);
        n.top = Val::Px(300.0);
    }
    frames(&mut app, 2);
    let button = app
        .world()
        .get::<Children>(select)
        .unwrap()
        .iter()
        .find(|c| app.world().get::<SelectButton>(*c).is_some())
        .unwrap();
    (app, select, button)
}
fn option_row(app: &mut App, id: &str) -> Entity {
    app.world_mut()
        .query::<(Entity, &OptionId)>()
        .iter(app.world())
        .find(|(_, o)| o.0 == id)
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("no option {id}"))
}

#[test]
fn t5_select_keyboard_open_navigate_pick_and_focus_returns() {
    let (mut app, _select, button) = select_app();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(button, FocusCause::Navigated);
    key_to(&mut app, button, KeyCode::ArrowDown, Key::ArrowDown, false);
    assert_eq!(
        count::<SelectPopup>(&mut app),
        1,
        "ArrowDown on the trigger opens"
    );
    let list = app
        .world_mut()
        .query_filtered::<Entity, With<SelectListBox>>()
        .single(app.world())
        .unwrap();
    let active = app.world().get::<ActiveDescendant>(list).unwrap().0;
    assert!(
        active.is_some_and(|r| app.world().get::<OptionId>(r).is_some()),
        "a row is active"
    );
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(list),
        "focus is in the popup"
    );

    for _ in 0..4 {
        key_to(&mut app, list, KeyCode::ArrowDown, Key::ArrowDown, false);
    }
    let c = option_row(&mut app, "c");
    let a = option_row(&mut app, "a");
    let now = app.world().get::<ActiveDescendant>(list).unwrap().0;
    assert!(
        now == Some(c) || now == Some(a),
        "past the end: stays on last or wraps, got {now:?}"
    );
    // Normalise to a known row for the pick.
    key_to(&mut app, list, KeyCode::End, Key::End, false);
    assert_eq!(
        app.world().get::<ActiveDescendant>(list).unwrap().0,
        Some(c)
    );

    key_to(&mut app, list, KeyCode::Enter, Key::Enter, false);
    assert_eq!(app.world().resource::<Proposed>().0, vec!["c".to_string()]);
    assert_eq!(count::<SelectPopup>(&mut app), 0, "closed");
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(button),
        "focus returns to the trigger"
    );
}

// ------------------------------ T6 dropdown --------------------------------

fn dropdown_app() -> (App, Entity) {
    let mut app = base();
    let world = app.world_mut();
    let mut state: SystemState<(Commands, DropdownStyle)> = SystemState::new(world);
    let root = {
        let (mut c, style) = state.get(world).unwrap();
        spawn_dropdown(
            &mut c,
            &style,
            "File",
            vec![
                MenuItemSpec::new("new").label("New"),
                MenuItemSpec::new("open").label("Open"),
                MenuItemSpec::new("save").label("Save"),
            ],
        )
    };
    state.apply(world);
    {
        let mut n = app.world_mut().get_mut::<Node>(root).unwrap();
        n.position_type = PositionType::Absolute;
        n.left = Val::Px(200.0);
        n.top = Val::Px(300.0);
    }
    frames(&mut app, 2);
    let button = app
        .world()
        .get::<Children>(root)
        .unwrap()
        .iter()
        .find(|c| app.world().get::<DropdownButton>(*c).is_some())
        .unwrap();
    (app, button)
}

fn open_dropdown_by_key(app: &mut App, button: Entity, code: KeyCode, logical: Key) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(button, FocusCause::Navigated);
    let window = app.world_mut().spawn(Window::default()).id();
    app.world_mut().trigger(FocusedInput::new(
        button,
        KeyboardInput {
            key_code: code,
            logical_key: logical,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        },
        window,
    ));
    // Harness gap: no VisibilityPlugin here, so rows never become
    // InheritedVisibility::VISIBLE, which Bevy's tab navigation requires.
    for _ in 0..4 {
        app.update();
        show_rows(app);
    }
}

#[test]
fn t6_dropdown_arrow_up_focuses_last_row_and_pick_fires_once() {
    let (mut app, button) = dropdown_app();
    open_dropdown_by_key(&mut app, button, KeyCode::ArrowUp, Key::ArrowUp);
    assert_eq!(count::<DropdownPopup>(&mut app), 1, "ArrowUp opens");
    let save = row(&mut app, "save");
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(save),
        "focus on the last row"
    );
    key_to(&mut app, save, KeyCode::Enter, Key::Enter, false);
    assert_eq!(
        app.world().resource::<Activated>().0,
        vec!["save".to_string()],
        "exactly once"
    );
    assert_eq!(count::<DropdownPopup>(&mut app), 0);
}

#[test]
fn t6_dropdown_escape_returns_focus_to_the_trigger() {
    let (mut app, button) = dropdown_app();
    open_dropdown_by_key(&mut app, button, KeyCode::ArrowUp, Key::ArrowUp);
    let save = row(&mut app, "save");
    key_to(&mut app, save, KeyCode::Escape, Key::Escape, false);
    assert_eq!(count::<DropdownPopup>(&mut app), 0, "Escape closes");
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(button),
        "focus returns to the trigger"
    );
}

// ------------------------- stale focus after any close ----------------------

/// `InputFocus` must be empty or name a live entity, never a despawned one.
fn assert_focus_live(app: &App, what: &str) {
    if let Some(f) = app.world().resource::<InputFocus>().get() {
        assert!(
            app.world().get_entity(f).is_ok(),
            "{what}: focus points at despawned {f:?}"
        );
    }
}

#[derive(Clone, Copy, Debug)]
enum Close {
    Escape,
    Pick,
    Outside(PointerButton),
}
const CLOSES: [Close; 4] = [
    Close::Escape,
    Close::Pick,
    Close::Outside(PointerButton::Primary),
    Close::Outside(PointerButton::Secondary),
];

fn close_with(app: &mut App, focused: Entity, how: Close) {
    match how {
        Close::Escape => key_to(app, focused, KeyCode::Escape, Key::Escape, false),
        Close::Pick => key_to(app, focused, KeyCode::Enter, Key::Enter, false),
        Close::Outside(b) => {
            let outside = app.world_mut().spawn(Node::default()).id();
            press(app, outside, b);
            app.world_mut().despawn(outside);
        }
    }
    frames(app, 3);
}

#[test]
fn stale_focus_never_survives_a_dropdown_close() {
    for how in CLOSES {
        let (mut app, button) = dropdown_app();
        open_dropdown_by_key(&mut app, button, KeyCode::ArrowUp, Key::ArrowUp);
        let save = row(&mut app, "save");
        close_with(&mut app, save, how);
        assert_eq!(count::<DropdownPopup>(&mut app), 0, "{how:?}: closed");
        assert_focus_live(&app, &format!("dropdown {how:?}"));
    }
}

#[test]
fn stale_focus_never_survives_a_select_close() {
    for how in CLOSES {
        let (mut app, _select, button) = select_app();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(button, FocusCause::Navigated);
        key_to(&mut app, button, KeyCode::ArrowDown, Key::ArrowDown, false);
        let list = app
            .world_mut()
            .query_filtered::<Entity, With<SelectListBox>>()
            .single(app.world())
            .unwrap();
        close_with(&mut app, list, how);
        assert_eq!(count::<SelectPopup>(&mut app), 0, "{how:?}: closed");
        assert_focus_live(&app, &format!("select {how:?}"));
    }
}

#[test]
fn context_menu_close_restores_the_focus_it_found_or_clears_it() {
    for how in CLOSES {
        let mut app = base();
        let before = app.world_mut().spawn(Node::default()).id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(before, FocusCause::Navigated);
        open_menu(&mut app, 200.0, 300.0);
        show_rows(&mut app);
        let rename = row(&mut app, "rename");
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(rename, FocusCause::Navigated);
        close_with(&mut app, rename, how);
        assert_eq!(count::<MenuAnchor>(&mut app), 0, "{how:?}: closed");
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(before),
            "{how:?}: focus restored"
        );

        // The remembered entity is gone by close time: clear, never dangle.
        let mut app = base();
        let before = app.world_mut().spawn(Node::default()).id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(before, FocusCause::Navigated);
        open_menu(&mut app, 200.0, 300.0);
        show_rows(&mut app);
        let rename = row(&mut app, "rename");
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(rename, FocusCause::Navigated);
        app.world_mut().despawn(before);
        close_with(&mut app, rename, how);
        assert_focus_live(&app, &format!("context menu {how:?}"));
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            None,
            "{how:?}: cleared"
        );
    }
}

#[test]
fn reopening_a_context_menu_keeps_the_original_focus_to_return_to() {
    let mut app = base();
    let before = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(before, FocusCause::Navigated);
    open_menu(&mut app, 100.0, 100.0);
    open_menu(&mut app, 300.0, 300.0);
    key(&mut app, KeyCode::Escape, Key::Escape);
    assert_eq!(count::<MenuAnchor>(&mut app), 0);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(before));
}
