//! Building the dialog, and keeping the sidebar in step with the tabs.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui_widgets::{SelectedTab, TabActivation, TabList, tablist_self_update};
use bevy_resvg::prelude::SvgAsset;
use bevy_tempera::dialog::{DialogConfig, DialogStyle, spawn_dialog};
use bevy_tempera::theme::{ColorPalette, FontHandle, Typography};

use crate::layout::SettingsLayout;
use crate::node::{
    SettingsBody, SettingsContentRow, SettingsDialog, SettingsOpen, SettingsSelfUpdate,
    SettingsSidebar, SidebarEntry,
};
use crate::tab::{SettingsTab, TabBody, TabId, TabLabel, TabOrder};

/// The build runs here. A host that parents content into a tab body should
/// order itself `.after` this — though content that polls for its body by
/// id does not need to care.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SettingsBuildSystems;

/// Theme and layout the build reads.
#[derive(SystemParam)]
pub struct SettingsStyle<'w> {
    /// The colour palette.
    pub palette: Res<'w, ColorPalette>,
    /// The type ramp.
    pub typography: Res<'w, Typography>,
    /// The font handles.
    pub font: Res<'w, FontHandle>,
    /// Style of the dialog card.
    pub dialog: DialogStyle<'w>,
    /// Settings layout.
    pub layout: Res<'w, SettingsLayout>,
}

/// Optional close-button icon.
///
/// tempera ships no icon assets and its dialog has no text fallback for a
/// close button, so a host that wants one supplies the handle. Absent means
/// the dialog is dismissed by Escape or the backdrop, which tempera handles
/// either way.
#[derive(Resource, Debug, Clone, Default, Reflect)]
#[reflect(Resource, Default)]
pub struct SettingsCloseIcon(pub Option<Handle<SvgAsset>>);

/// The dialog title. A host renames it without forking the crate.
#[derive(Resource, Debug, Clone, Reflect)]
#[reflect(Resource, Default)]
pub struct SettingsTitle(pub String);

impl Default for SettingsTitle {
    fn default() -> Self {
        Self("Settings".to_string())
    }
}

/// The tabs a host has declared, in sidebar order.
///
/// Sorted by [`TabOrder`] then [`TabId`], so the order is a declaration
/// rather than an accident of which system ran first.
pub fn ordered_tabs(tabs: &Query<(&TabId, &TabLabel, &TabOrder), With<SettingsTab>>) -> Vec<TabId> {
    let mut all: Vec<(&TabOrder, &TabId)> = tabs.iter().map(|(id, _, order)| (order, id)).collect();
    all.sort_by(|a, b| a.0.cmp(b.0).then_with(|| a.1.cmp(b.1)));
    all.into_iter().map(|(_, id)| id.clone()).collect()
}

/// Run condition for [`build_settings`]: is there anything to build?
///
/// The shell is polled for until it exists (it waits on the font). After that
/// the build only has work when a tab was declared, re-declared or removed, or
/// a sidebar entry or body it owns was removed (so the reconcile can restore
/// it), or the shell parts it parents into have just appeared.
pub(crate) fn settings_need_build(
    dialogs: Query<(), With<SettingsDialog>>,
    tabs: Query<(), (With<SettingsTab>, Or<(Added<SettingsTab>, Changed<TabId>)>)>,
    shell: Query<(), Or<(Added<SettingsSidebar>, Added<SettingsBody>)>>,
    mut removed_tabs: RemovedComponents<SettingsTab>,
    mut removed_entries: RemovedComponents<SidebarEntry>,
    mut removed_bodies: RemovedComponents<TabBody>,
) -> bool {
    // Drain every reader, whether or not an earlier one already said yes.
    let removed = removed_tabs.read().count()
        + removed_entries.read().count()
        + removed_bodies.read().count();
    dialogs.is_empty() || !tabs.is_empty() || !shell.is_empty() || removed > 0
}

/// Spawn the dialog once, then keep its sidebar and bodies matching the
/// declared tabs.
///
/// One system rather than a spawn-once plus a reconcile, because they are
/// the same code path: a tab declared on frame 1 and a tab declared by an
/// extension on frame 900 must produce the same sidebar entry and the same
/// body.
pub(crate) fn build_settings(
    mut commands: Commands,
    style: SettingsStyle,
    title: Res<SettingsTitle>,
    close_icon: Res<SettingsCloseIcon>,
    self_update: Res<SettingsSelfUpdate>,
    tabs: Query<(&TabId, &TabLabel, &TabOrder), With<SettingsTab>>,
    dialogs: Query<(), With<SettingsDialog>>,
    sidebars: Query<(Entity, &SelectedTab), With<SettingsSidebar>>,
    // The id of a selected tab whose entry was dropped; see below.
    mut lost_selection: Local<Option<TabId>>,
    bodies: Query<(Entity, &TabId), With<TabBody>>,
    entries: Query<(Entity, &SidebarEntry)>,
    body_parents: Query<Entity, With<SettingsBody>>,
) {
    let ordered = ordered_tabs(&tabs);

    // Spawn the shell once.
    if dialogs.is_empty() {
        if style.font.regular.is_none() {
            // Rows spawned before the font loads render with no glyphs and
            // never re-measure. Wait.
            return;
        }
        spawn_shell(&mut commands, &style, &title, &close_icon, *self_update);
        return;
    }

    let Ok((sidebar, selected)) = sidebars.single() else {
        return;
    };
    let Ok(body_parent) = body_parents.single() else {
        return;
    };

    // Add an entry + body for each declared tab that has neither, and drop
    // both for any that is no longer declared.
    let have_entry: Vec<TabId> = entries.iter().map(|(_, e)| e.0.clone()).collect();
    let have_body: Vec<TabId> = bodies.iter().map(|(_, id)| id.clone()).collect();

    for id in &ordered {
        if !have_entry.contains(id) {
            let label = tabs
                .iter()
                .find(|(tab_id, _, _)| *tab_id == id)
                .map(|(_, label, _)| label.0.clone())
                .unwrap_or_default();
            let entry = spawn_sidebar_entry(&mut commands, &style, sidebar, id.clone(), label);
            // The selection is an entity, and this entry is a new one: if the
            // tab it stands for was the selected one when it was dropped,
            // select it again, so a tab an extension re-declares keeps its
            // selection as the `TabId` used to.
            if lost_selection.as_ref() == Some(id) {
                commands.entity(sidebar).insert(SelectedTab(Some(entry)));
                *lost_selection = None;
            }
        }
        if !have_body.contains(id) {
            commands.spawn((
                TabBody,
                id.clone(),
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::vertical(Val::Px(8.0)),
                    display: Display::None,
                    ..default()
                },
                ChildOf(body_parent),
            ));
        }
    }

    for (entity, entry) in &entries {
        if !ordered.contains(&entry.0) {
            if selected.0 == Some(entity) {
                *lost_selection = Some(entry.0.clone());
            }
            commands.entity(entity).despawn();
        }
    }
    for (entity, id) in &bodies {
        if !ordered.contains(id) {
            // Despawns the host's content with it — the same contract
            // `bevy_tempera_dock` gives a pane dropped from the layout.
            commands.entity(entity).despawn();
        }
    }
}

fn spawn_shell(
    commands: &mut Commands,
    style: &SettingsStyle,
    title: &SettingsTitle,
    close_icon: &SettingsCloseIcon,
    self_update: SettingsSelfUpdate,
) {
    let layout = &style.layout;
    let mut config = DialogConfig::new()
        .title(title.0.clone())
        .size(layout.width, layout.height);
    if let Some(icon) = &close_icon.0 {
        config = config.closable_with_icon(icon.clone());
    }
    let parts = spawn_dialog(commands, &style.dialog, config);

    commands
        .entity(parts.root)
        .insert((SettingsDialog, SettingsOpen(false)));

    // `flex_grow` rather than a hand-computed height: the content row takes
    // whatever the title bar leaves, so this crate never has to know how
    // tall tempera draws it.
    let row = commands
        .spawn((
            SettingsContentRow,
            Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(parts.content),
        ))
        .id();

    let sidebar = commands
        .spawn((
            SettingsSidebar,
            // Bevy's tab list does the behaviour; up/down move focus and, with
            // `Automatic`, the selection, so the arrow keys *are* the sidebar's
            // keyboard navigation.
            TabList {
                orientation: bevy::ui_widgets::ControlOrientation::Vertical,
                activation: TabActivation::Automatic,
            },
            Node {
                width: Val::Px(layout.sidebar_width),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(Val::Px(8.0), Val::Px(12.0)),
                row_gap: Val::Px(2.0),
                border: UiRect::right(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(style.palette.border),
            BackgroundColor(style.palette.background),
            ChildOf(row),
        ))
        .id();
    if !self_update.0 {
        // A host-wide `TemperaSelfUpdatePlugin` would otherwise apply this list
        // too: its `tablist_self_update` skips lists carrying this marker.
        commands
            .entity(sidebar)
            .insert(bevy_tempera::self_update::SelfUpdateOptOut);
    } else {
        // Scoped to this entity: `ValueChange` targets its `source`, so an
        // entity observer sees only this list's proposals. The global
        // `tablist_self_update` would apply every `TabList` in the app.
        commands.entity(sidebar).observe(tablist_self_update);
    }

    commands.spawn((
        SettingsBody,
        bevy::ui_widgets::ScrollArea,
        Node {
            flex_grow: 1.0,
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            overflow: Overflow::scroll_y(),
            ..default()
        },
        ChildOf(row),
    ));
}

fn spawn_sidebar_entry(
    commands: &mut Commands,
    style: &SettingsStyle,
    sidebar: Entity,
    id: TabId,
    label: String,
) -> Entity {
    let entry = commands
        .spawn((
            SidebarEntry(id),
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::NONE),
            ChildOf(sidebar),
        ))
        .id();

    commands.spawn((
        Text::new(label),
        style.font.text_font(style.typography.sm),
        TextColor(style.palette.muted_foreground),
        ChildOf(entry),
        bevy::picking::Pickable::IGNORE,
    ));
    entry
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_build_sleeps_until_a_tab_changes() {
        let mut world = World::new();
        let need = world.register_system(settings_need_build);
        let run = |world: &mut World| world.run_system(need).unwrap();

        assert!(run(&mut world), "no dialog yet: keep polling for the font");

        world.spawn(SettingsDialog);
        assert!(!run(&mut world), "nothing declared, nothing to do");

        let tab = world.spawn((SettingsTab, TabId::from("general"))).id();
        assert!(run(&mut world), "a declared tab is work");
        assert!(!run(&mut world), "and only once");

        world.entity_mut(tab).despawn();
        assert!(run(&mut world), "a retired tab is work");
        assert!(!run(&mut world));

        // The reconcile restores an entry or body something else removed.
        let body = world.spawn(TabBody).id();
        world.entity_mut(body).despawn();
        assert!(run(&mut world));
    }
}
