# Changelog

## Unreleased: plugin layout (A2)

### Migration notes

tempera no longer adds any Bevy plugin on your behalf, and `ThemePlugin` is
added only by `TemperaPlugins`. Your app must now add:

- **`DefaultPlugins`** (or, headless, `UiWidgetsPlugins` + `InputFocusPlugin` +
  `InputDispatchPlugin`). It already contains Bevy's button, checkbox, slider,
  radio group, text input, menu, popover, dialog, modal dialog, scroll area and
  pointer-focus plugins; tempera used to add them (guarded) itself.
- **`bevy_resvg::plugin::SvgPlugin`**. Icons are SVG; without the loader every
  icon stays blank, so `TemperaPlugins` asserts it.
- **`TabNavigationPlugin`** (`bevy::input_focus::tab_navigation`). Without it
  Tab / Shift+Tab do not move focus. Not asserted.
- **`CursorIconPlugin`** (`bevy::picking::cursor`). Without it the pointer
  cursor does not change over widgets. Not asserted. It is no longer part of
  `TemperaPlugins`.

```rust
use bevy::input_focus::tab_navigation::TabNavigationPlugin;
use bevy::picking::cursor::CursorIconPlugin;
use bevy::prelude::*;
use bevy_resvg::plugin::SvgPlugin;
use tempera::TemperaPlugins;

App::new()
    .add_plugins((DefaultPlugins, TabNavigationPlugin, CursorIconPlugin, SvgPlugin))
    .add_plugins(TemperaPlugins)
    .run();
```

If a prerequisite is missing, `TemperaPlugins` panics at startup with a message
naming what to add. The check runs in `Plugin::finish`, so the order you call
`add_plugins` in does not matter. Bevy's `FeathersPlugins` adds
`TabNavigationPlugin` and `CursorIconPlugin` unguarded, which is why tempera
leaves them to you: adding them twice panics.

Also:

- **Individual widget plugins** (`ButtonStylePlugin`, ...) no longer add
  `ThemePlugin`. If you add them one by one instead of `TemperaPlugins`, add
  `ThemePlugin` yourself. They stay `pub`, so
  `TemperaPlugins.build().disable::<ButtonStylePlugin>()` works.
- **`TemperaPlugin` is removed** (it was deprecated). Use `TemperaPlugins`.
- **`TemperaSettingsPlugin`** no longer adds `ScrollAreaPlugin` or initialises
  `MouseScrollPixelsPerLine`; it asserts `ScrollAreaPlugin` is present (it is in
  `DefaultPlugins`).
- `tempera-dock` and `tempera-input` add no Bevy plugins and needed no change.

### Added

- `tempera::TemperaCorePlugin`, first in `TemperaPlugins`: adds nothing, asserts
  the prerequisites above.

### Changed

- `tempera`'s `bevy` dependency no longer enables `bevy_winit`, `x11`,
  `wayland`, `system_clipboard` or `bevy_render`; windowing and clipboard are the
  host's choice. Examples and tests get them from the dev-dependency.

## Unreleased: crate split (A1)

### Added

- New crate `tempera-widgets` (lib `tempera_widgets`): the unstyled behaviour
  layer, modelled on `bevy_ui_widgets`. It depends on `bevy` only and has an
  empty `TemperaWidgetsPlugin`; behaviour moves in over later changes. See
  `docs/design/002-bevy-native-architecture.md`.
- `tempera::TemperaPlugins`, a `PluginGroup` (modelled on `UiWidgetsPlugins`)
  that adds `ThemePlugin` first and then every widget plugin.
- `tempera::TemperaSystems` (`Tokens`, `Repaint`, `Sync`, `Command`,
  `ContextMenu`), public system sets for ordering against tempera's `Update`
  systems. Membership only; no new ordering.
- A workspace layering test (`crates/tempera-widgets/tests/layering.rs`):
  `tempera-widgets`, `tempera-tree` and `tempera-input` must not depend on
  `tempera-theme` or `tempera`, and `tempera-theme` must not depend on `tempera`.

### Changed

- Package `tempera-widgets` renamed to `tempera` (see migration notes below).

## Unreleased: Bevy 0.20 migration

### Migration notes

- **Package `tempera-widgets` is now `tempera`.** The styled widget crate moved
  to `crates/tempera`. Its library name was already `tempera`, so `use
  tempera::...` is unchanged; only `Cargo.toml` dependency lines that named the
  package `tempera-widgets` (or `package = "tempera-widgets"`) must change to
  `tempera`.
- **`TemperaPlugin` is replaced** by `TemperaPlugins` (see A2 above). The group
  does not tolerate a host that already added some of the widget plugins
  (Bevy panics on a duplicate); add either the group or individual plugins.

- **Keybind persistence is host-owned.** Removed `KeybindsPath`,
  `SavedKeybinds::load`, `SavedKeybinds::save`, `SavedKeybinds::storage_path`,
  `scratch_keybinds_path`, `TemperaInputPlugin::new` and `TemperaInputPlugin::at`.
  `TemperaInputPlugin` is now a unit struct. Load your `SavedKeybinds`
  (serde `Deserialize`) and `insert_resource` it before adding the plugin.
  To save, run a system on `resource_changed::<SavedKeybinds>` (rebinding
  mutates the resource through `ResMut`). See the `TemperaInputPlugin` docs
  for a full example.
- **`tempera_dock::window_chrome::WindowChromeInset` removed.** The library no
  longer touches window chrome or reserves a macOS traffic-light inset. Apply
  your own leading padding in the host app if you use a transparent title bar.
- **`SettingsLayout::scroll_speed` removed.** Scrolling is handled by Bevy's
  `ScrollArea`; tune scrolling through Bevy's scroll settings instead.
- **`TooltipShortcutFor` moved** from `tempera::tooltip` to
  `tempera_input::widgets` (feature `widgets`). `TemperaInputPlugin` now adds
  `TemperaInputWidgetsPlugin` automatically under that feature.
- The command palette focuses its input, and a dialog focuses its card,
  whenever it becomes visible. Escape closes a dialog through Bevy
  `ModalDialog`'s `RequestClose`, which tempera reports as `DialogDismissed`.
