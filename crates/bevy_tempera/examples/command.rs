//! Command-palette demo. The palette is spawned centered on the
//! window. Type to filter, Up/Down to move selection, Enter to
//! activate, click to activate.
//!
//! The palette does no matching: it emits the query (`ValueChange<String>`)
//! and this app hides the items that do not match and tells the palette which
//! characters matched (`MatchRanges`), here with a tiny inline subsequence
//! matcher ("cal" matches "Calendar", "pfl" matches "Profile").
//!
//! `--screenshot <path>` captures frame 120 and exits.

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::ui_widgets::ValueChange;
use bevy_tempera::prelude::*;

fn parse_screenshot_arg() -> Option<PathBuf> {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
}

#[derive(Resource)]
struct ScreenshotRequest {
    path: PathBuf,
    frames: u32,
    target: u32,
    captured: bool,
}

fn auto_screenshot(
    mut commands: Commands,
    mut req: ResMut<ScreenshotRequest>,
    mut exit: MessageWriter<AppExit>,
) {
    req.frames += 1;
    if req.frames == req.target && !req.captured {
        req.captured = true;
        let path = req.path.clone();
        info!("[screenshot] capturing -> {}", path.display());
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    }
    if req.captured && req.frames > req.target + 30 {
        exit.write(AppExit::Success);
    }
}

fn main() {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins,
        // Host-owned: tempera adds no Bevy plugin on your behalf. Feathers
        // paints the theme and adds tab navigation and cursor icons.
        bevy_feathers::FeathersPlugins,
        bevy_resvg::plugin::SvgPlugin,
    ))
    .add_plugins(TemperaPlugins)
    .add_systems(Startup, setup);
    if let Some(path) = parse_screenshot_arg() {
        app.insert_resource(ScreenshotRequest {
            path,
            frames: 0,
            target: 120,
            captured: false,
        })
        .add_systems(Update, auto_screenshot);
    }
    app.run();
}

fn setup(mut commands: Commands, asset_server: Res<AssetServer>, mut font: ResMut<FontHandle>) {
    commands.spawn(Camera2d);
    let inter: Handle<Font> = asset_server.load("fonts/Inter-Regular.ttf");
    font.regular = Some(inter);

    commands.queue(|world: &mut World| {
        world.run_system_cached(spawn_palette).ok();
    });
}

fn spawn_palette(mut commands: Commands, command_style: CommandStyle, palette: Res<ColorPalette>) {
    let backdrop = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                padding: UiRect::top(Val::Px(120.0)),
                ..default()
            },
            BackgroundColor(palette.background),
        ))
        .id();

    let cmd = spawn_command(
        &mut commands,
        &command_style,
        "Type a command or search…",
        vec![
            CommandSection::new("Suggestions")
                .item(
                    CommandItemSpec::new("calendar")
                        .label("Calendar")
                        .shortcut(["⌘", "C"]),
                )
                .item(CommandItemSpec::new("emoji").label("Search Emoji"))
                .item(
                    CommandItemSpec::new("calculator")
                        .label("Calculator")
                        .disabled(),
                ),
            CommandSection::new("Settings")
                .item(
                    CommandItemSpec::new("profile")
                        .label("Profile")
                        .shortcut(["⌘", "P"]),
                )
                .item(
                    CommandItemSpec::new("billing")
                        .label("Billing")
                        .shortcut(["⌘", "B"]),
                )
                .item(
                    CommandItemSpec::new("settings")
                        .label("Settings")
                        .shortcut(["⌘", "S"]),
                ),
        ],
    );
    commands
        .entity(cmd)
        .insert(ChildOf(backdrop))
        .observe(|on: On<CommandActivated>| info!("activated: {}", on.id))
        .observe(match_items);
}

/// The app's matcher: case-insensitive subsequence. Matching items are shown
/// with their matched characters recorded; the rest are hidden.
fn match_items(
    on: On<ValueChange<String>>,
    items: Query<(Entity, &CommandItem)>,
    mut commands: Commands,
) {
    for (entity, item) in &items {
        match subsequence(&item.label, &on.value) {
            Some(ranges) => {
                commands.entity(entity).remove::<CommandHidden>();
                if ranges.is_empty() {
                    commands.entity(entity).remove::<MatchRanges>();
                } else {
                    commands.entity(entity).insert(MatchRanges(ranges));
                }
            }
            None => {
                commands.entity(entity).insert(CommandHidden);
            }
        }
    }
}

/// Byte ranges of `label` that spell `query` in order, ignoring case; `None`
/// when it does not. An empty query matches with no ranges.
fn subsequence(label: &str, query: &str) -> Option<Vec<std::ops::Range<usize>>> {
    let mut wanted = query.chars().flat_map(char::to_lowercase).peekable();
    let mut ranges = Vec::new();
    for (at, c) in label.char_indices() {
        let Some(&w) = wanted.peek() else { break };
        if c.to_lowercase().next() == Some(w) {
            ranges.push(at..at + c.len_utf8());
            wanted.next();
        }
    }
    wanted.peek().is_none().then_some(ranges)
}
