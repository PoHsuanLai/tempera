# bevy_tempera

Theme-aware widgets for `bevy_ui`, and the application shell built out of them.

## Install

```sh
cargo add bevy_tempera
# optional integrations: dock chrome, keybind/command widgets
cargo add bevy_tempera --features dock,input
```

| bevy | bevy_tempera |
| --- | --- |
| 0.20 | 0.1 |

Features: `dock` styles the dock (divider tint, page-strip chips, section cards);
`input` adds command-backed tooltip shortcuts and menu registries. Each also re-exports
its crate (`bevy_tempera::dock_core`, `bevy_tempera::input_core`), so `bevy_tempera`
is the only dependency you need.

## Crates

| crate | owns |
| --- | --- |
| `bevy_tempera_theme` | design tokens: spacing, palette, type ramp |
| `bevy_tempera_widgets` | unstyled widget behaviour (like `bevy_ui_widgets`) |
| `bevy_tempera` | styled widgets (like `bevy_feathers`) |
| `bevy_tempera_input` | keybinds, commands, conditions, dispatch |
| `bevy_tempera_dock` | panes, splits, resize, layout persistence |
| `bevy_tempera_tree` | tree hierarchy, expansion, filtering |
| `bevy_tempera_settings` | tabbed settings dialog chrome |

## Setup

```rust
use bevy::prelude::*;
use bevy_feathers::FeathersPlugins;
use bevy_resvg::plugin::SvgPlugin;
use bevy_tempera::TemperaPlugins;

App::new()
    .add_plugins((DefaultPlugins, FeathersPlugins, SvgPlugin))
    .add_plugins(TemperaPlugins)
    .run();
```

`TemperaPlugins` adds no Bevy plugin for you; missing prerequisites panic at startup
with the plugin's name. `FeathersPlugins` is required: tempera's palette fills
`bevy_feathers`' `UiTheme`, and Feathers' systems paint from it, so Feathers widgets and
tempera widgets share colours. Arrow-key focus navigation is opt-in
(`directional::ArrowKeyNavigationPlugin`).

## Links

- [API docs](https://docs.rs/bevy_tempera)
- [Examples](crates/bevy_tempera/examples)
- [Design](docs/design/002-bevy-native-architecture.md)
- [Changelog](CHANGELOG.md)

## License

MIT or Apache-2.0, at your option.
