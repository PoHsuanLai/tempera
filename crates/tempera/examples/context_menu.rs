//! Right-click anywhere in the window to open a tempera context menu.
//! Click an item, click outside, or press Escape to close.

use bevy::picking::events::PointerPress;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use tempera::context_menu::MenuItemActivated;
use tempera::prelude::*;

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins,
            // Host-owned: tempera adds no Bevy plugin on your behalf.
            bevy::input_focus::tab_navigation::TabNavigationPlugin,
            bevy::picking::cursor::CursorIconPlugin,
            bevy_resvg::plugin::SvgPlugin,
        ))
        .add_plugins(TemperaPlugins)
        .add_systems(Startup, setup)
        .add_observer(open_on_right_click)
        .add_systems(Update, log_activation)
        .run();
}

fn setup(mut commands: Commands, asset_server: Res<AssetServer>, mut font: ResMut<FontHandle>) {
    commands.spawn(Camera2d);

    // Use Inter so menu shortcut glyphs (⌘, ⌫, arrows) render correctly.
    // Tempera consumers point FontHandle at whatever font fits their app —
    // here we reuse the copy that ships with dawai-theme.
    let inter: Handle<Font> = asset_server.load("fonts/Inter-Regular.otf");
    font.regular = Some(inter.clone());

    commands.spawn((
        Text::new("Right-click anywhere"),
        TextFont {
            font: bevy::text::FontSource::Handle(inter),
            font_size: FontSize::Px(18.0),
            ..default()
        },
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(20.0),
            top: Val::Px(20.0),
            ..default()
        },
    ));
}

/// A secondary press anywhere opens the menu at the pointer. The press
/// bubbles up to the window, so only act on the first hop.
fn open_on_right_click(on: On<PointerPress>, mut writer: MessageWriter<OpenContextMenu>) {
    if on.button != PointerButton::Secondary || on.event_target() != on.original_event_target() {
        return;
    }
    writer.write(OpenContextMenu(MenuRequest::new(
        on.pointer.position,
        vec![
            MenuItemSpec::new("rename").label("Rename"),
            MenuItemSpec::new("duplicate")
                .label("Duplicate")
                .shortcut("⌘D"),
            MenuItemSpec::new("export").label("Export…").shortcut("⌘E"),
            MenuItemSpec::new("more").label("More").children(vec![
                MenuItemSpec::new("copy_path").label("Copy path"),
                MenuItemSpec::new("reveal").label("Reveal in folder"),
            ]),
            MenuItemSpec::new("locked").label("Locked Item").disabled(),
            MenuItemSpec::new("delete")
                .label("Delete")
                .shortcut("⌫")
                .destructive()
                .separator_before(),
        ],
    )));
}

fn log_activation(mut reader: MessageReader<MenuItemActivated>) {
    for ev in reader.read() {
        info!("activated: {}", ev.id);
    }
}
