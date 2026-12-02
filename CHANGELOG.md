# Changelog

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

### Deprecated

- `TemperaPlugin`: use `TemperaPlugins`.

## Unreleased: Bevy 0.20 migration

### Migration notes

- **Package `tempera-widgets` is now `tempera`.** The styled widget crate moved
  to `crates/tempera`. Its library name was already `tempera`, so `use
  tempera::...` is unchanged; only `Cargo.toml` dependency lines that named the
  package `tempera-widgets` (or `package = "tempera-widgets"`) must change to
  `tempera`.
- **`TemperaPlugin` is deprecated** in favour of `TemperaPlugins`. The group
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
