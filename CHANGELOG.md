# Changelog

## Unreleased: Bevy 0.20 migration

### Migration notes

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
