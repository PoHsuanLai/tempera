# Changelog

## 0.1.0 — 2026-12-03

First release on crates.io. The crates were renamed from `tempera*` to
`bevy_tempera*` before first publication, and the version restarts at 0.1.0 for
the new names. Everything below is relative to the pre-release git-dependency
versions (`tempera`, `tempera-widgets`, `tempera-theme`, `tempera-dock`,
`tempera-tree`, `tempera-input`, `tempera-settings`); the per-step history is in
git. Targets Bevy 0.20.

### Migrating from the git-dependency crates

| before | after |
| --- | --- |
| `tempera` | `bevy_tempera` (`use bevy_tempera::button`) |
| `tempera-widgets` | `bevy_tempera_widgets` |
| `tempera-theme` | `bevy_tempera_theme` (also re-exported as `bevy_tempera::theme`) |
| `tempera-dock`, `-tree`, `-input`, `-settings` | `bevy_tempera_dock`, `_tree`, `_input`, `_settings` |
| `tempera-input = { features = ["widgets"] }` | `bevy_tempera = { features = ["input"] }` |
| `tempera-input::widgets::*` | `bevy_tempera::input::*` |
| (new) | `bevy_tempera = { features = ["dock"] }` for dock colours |

Type names (`TemperaPlugins`, `TemperaSystems`, `TemperaInputPlugin`, ...) are
unchanged by the crate rename; the renames in Changed are separate.

### Added

- **Crate split.** `bevy_tempera_widgets` is the unstyled behaviour layer (state,
  input, events, accessibility; the counterpart of `bevy_ui_widgets`);
  `bevy_tempera` is the styled layer (the counterpart of `bevy_feathers`);
  `bevy_tempera_theme` holds the tokens. A test enforces that lower layers do not
  depend on higher ones, with every feature on.
- **`TemperaPlugins`** replaces `TemperaPlugin`. It adds no Bevy plugin on your
  behalf. Add `DefaultPlugins` (or `UiWidgetsPlugins` + `InputFocusPlugin` +
  `InputDispatchPlugin`), `bevy_resvg`'s `SvgPlugin` (asserted: icons are blank
  without it) and `bevy_feathers`' `FeathersPlugins` (asserted, see Theme tokens).
  A missing prerequisite panics at startup and names it.
- **Features** `dock` and `input` on `bevy_tempera`: dock chrome (divider hover tint,
  page-strip chips, section cards) and command-backed shortcuts and menu registries.
- **Theme API.** `ThemeConfig` (`Base`, `Density`, `TextScale`) generates `Tokens`,
  `Spacing` and `Typography`; `Metrics` and `StyledNode` read them.
- **Theme on `bevy_feathers`.** `bevy_feathers` is now a required plugin
  (`FeathersPlugins`, which also supplies `TabNavigationPlugin` and `CursorIconPlugin`;
  do not add those yourself). `ColorPalette` stays the typed source of truth and
  `TemperaThemePlugin` publishes it into Feathers' `UiTheme` (comparing before it
  writes, and again if you replace `UiTheme`); Feathers' systems repaint. Nodes
  declare their colour with Feathers' components, and `theme::tokens` holds the keys:
  `feathers.window.bg`, `feathers.text.main`, `feathers.text.dim` and
  `feathers.focus.ring` are shared with Feathers' widgets, the rest are `tempera.*`.
  The palette sets the base colour of those four shared keys; contextual (`ThemeContext`)
  overrides stay the host's. `ThemeConfig` also syncs once before `Startup`
  (`ThemeSystems::SyncConfig` for ordering).
  `ThemeTextColor` paints an existing `TextColor` (put it on the `Text` entity).
  `contrast_ratio(a, b)` (WCAG 2.x).

  | before | after |
  | --- | --- |
  | `ThemeToken` enum | `ThemeToken` string key (`bevy_feathers::theme`), consts in `theme::tokens` |
  | `ThemeToken::Background` / `Foreground` / `MutedForeground` / `Ring` | `tokens::BACKGROUND` / `FOREGROUND` / `MUTED_FOREGROUND` / `RING` (Feathers keys) |
  | `ThemeToken::Card`, `Primary`, `Border`, `Scrim`, ... | `tokens::CARD`, `PRIMARY`, `BORDER`, `SCRIM`, ... (`tempera.*`) |
  | `ThemeBg(t)` / `ThemeBorder(t)` / `ThemeFg(t)` | `ThemeBackgroundColor(t)` / `ThemeBorderColor(t)` / `ThemeTextColor(t)` |
  | `ThemeToken::resolve(&palette)` | `tokens::entries(&palette)` |
  | `repaint_theme_tokens` | removed (Feathers' `update_theme`) |
- **CSS-style transitions.** `Transition<T>` (fixed duration, cubic-bezier easing,
  retargeting), `TransitionPlugin<T>`, a `ReducedMotion` resource, and a `Motion`
  token (150 ms, standard curve).
- **Dock.** `DockMinSize(Vec2)` on the `DockRoot` (the smallest size the layout needs,
  to copy into `Window::resize_constraints`); `PaneMinSize` holds during layout.
- **Opt-in arrow-key focus navigation**: `directional::ArrowKeyNavigationPlugin`
  (add it with Bevy's `DirectionalNavigationPlugin`).
- **`TemperaSelfUpdatePlugin`** and the `self_update` observers, for hosts that want
  widgets to apply their own changes (see Changed).
- `Reflect` and type registration on public components, resources and events;
  optional `TemperaTreePlugin`; `CommandSystems` sets for the command palette.
- Tabs, selects, dropdowns, context menus, tooltips and submenus are built on Bevy's
  `TabList`/`Tab`, `MenuButton`/`MenuPopup` and `Popover`.

### Changed

- **Widgets propose, the app decides.** A click, drag or keystroke emits a
  `ValueChange<T>` and leaves the widget's state alone. To get the old behaviour add
  `TemperaSelfUpdatePlugin` (not part of `TemperaPlugins`), register individual
  observers from `bevy_tempera::self_update`, or handle `ValueChange` yourself.
  Do not register Bevy's `slider_self_update` next to a number field.
- **Events are `EntityEvent`s.** `DialogDismissed`, `MenuItemActivated`,
  `MenuClosed` and `TextSubmitted` are observed with `On<..>`, not read with
  `MessageReader`. `MenuItemActivated` targets the activated row (`item`) and carries
  the menu `id` plus `origin`, an echo of `MenuItemSpec::origin`; `MenuClosed` carries
  the closed `root`.
- **Tabs** are Bevy's `TabList`/`Tab`/`SelectedTab` with `ValueChange<Option<Entity>>`.
  `TabsActive`, `TabTrigger`, `TabsChangeRequested`, `TabsChanged` and
  `ActiveTab` are gone.
- **Command palette** no longer filters: typing fires `ValueChange<String>`; the app
  marks items `CommandHidden` and may attach `MatchRanges`. Bevy's `Selected`
  replaces `CommandSelection`.
- **Cards** are a Bevy `Checkbox` header (`Checked` = expanded); `CardExpanded` and
  `CardState` are removed. **Toasts** no longer vanish on their own: a finished toast
  fires an event and the app despawns it; the stack is no longer positioned from the
  primary window.
- **Animation.** `Spring`, `EaseTween`, `Lerpable` and `SMOOTH_DURATION_SECS` are
  replaced by `Transition<T>` (`Transition::<f32>::themed(v, &tokens.motion)`);
  switch, checkbox and toast motion now takes 150 ms.
- **Dock styling** is in `bevy_tempera::dock`; `bevy_tempera_dock` no longer depends on
  the theme and emits state (`Hovered`, `Checked`, `RowHeight`) for a styled layer to
  paint. `DividerStyle` and `PageStripStyle` split into a layout half (dock) and a
  colour half (styled); `add_row(commands, body, row)` lost its style arguments.
  `Boundaries` is a read-only `SystemParam` over `PaneBoundary`; `PageStrip(Entity)`
  is a relationship.
- **Input.** `When` is a one-shot system (evaluate with
  `bevy_tempera_input::condition::passes`); commands register through `CommandId`
  hooks, so `Commands::spawn` works. Keybind persistence is host-owned:
  `TemperaInputPlugin` is a unit struct and you insert your own `SavedKeybinds`.
- **Settings.** Selection is `SelectedTab` on the sidebar, read and set through the
  `SettingsTabs` `SystemParam`. The dialog works out of the box; insert
  `SettingsSelfUpdate(false)` to receive proposals instead.
- `spawn_separator` no longer takes a style argument (the rule is painted from the
  `Border` theme token), and `SeparatorStyle` is removed.
- `button::Selected` is now a re-export of `bevy::ui::Selected`, not a type of its own.
- Id and spec components (`PaneId`, `CommandId`, `TreeId`, `ButtonVariant`, ...) are
  `#[component(immutable)]`: replace by inserting a new value.
- Closing a context menu restores the focus it found; Escape on a dropdown row
  refocuses the trigger.
- **`ThemeConfig` drives the tokens.** `Tokens`, `Spacing` and `Typography` are rebuilt
  from it whenever it changes, insertion included; an incoherent config logs and keeps
  the old tokens. Do not insert `Tokens` yourself.
- **Chord persistence fails loudly.** `Chord::serialize` returns `None` if any key has
  no name; `Chord::deserialize` returns `None` if any name is unknown (both used to
  drop the key, so `Ctrl+<unnamed>` reloaded as bare `Ctrl`). A bad saved entry is
  skipped with a warning and the default stays; `rebind` returns
  `RebindError::UnnamedKey` and changes nothing.
- **Layout `apply` returns `Result`.** `DockLayout::apply` and `TreeState::apply` return
  `Result<(), ApplyError>` (one enum per crate) instead of logging; the dock now also
  refuses a future-`version` file, as the tree did.
- **Naming.**
  - Styled plugins are `XStylePlugin` (`CardStylePlugin`, `SelectStylePlugin`,
    `TooltipStylePlugin`, `ToastStylePlugin`, `CommandStylePlugin`,
    `NumberFieldStylePlugin`, `TabsStylePlugin`, `DialogStylePlugin`,
    `ContextMenuStylePlugin`, `DropdownMenuStylePlugin`, `KbdStylePlugin`,
    `ListRowStylePlugin`, `SettingRowStylePlugin`, `TreeRowStylePlugin`,
    `SeparatorStylePlugin`, `ProgressStylePlugin`); `TemperaInputWidgetsPlugin` is
    `TemperaInputStylePlugin`; `ThemePlugin` is `TemperaThemePlugin`.
  - `DockBuildSet`, `DockChipSet`, `SettingsBuildSet` are `DockBuildSystems`,
    `DockChipSystems`, `SettingsBuildSystems`.
  - `SubmitText` is `TextSubmitted`; `dialog/messages.rs` is `events.rs`.
  - Spawn variants: `_sized` for a size enum (`spawn_button_sized`,
    `spawn_switch_sized`), `_with(.., Spec)` otherwise: `spawn_number_field_with`
    (was `_configured`), `spawn_text_input_with(.., TextInputSpec)` (was `_variant` and
    `_with_icon`), `spawn_command_with(.., CommandSpec)` (was `_with_icon`),
    `spawn_kbd_with(.., KbdSpec, ..)` (was `spawn_kbd_in`).
- **Public surface.** `bevy_tempera`'s `repaint_needed`, `repaint_needed_on` and
  `checked_removed_on`, the input crate's `dispatch_commands`, `drain_held_claims`,
  `HeldClaims`, `apply_saved_bindings`, `strip_unbound_keybinds`,
  `dispatch_has_work`, and the dock's `redistribute_flex` are crate-private;
  `apply_active_page` is `#[doc(hidden)]`. The chord constructors are
  `bevy_tempera_input::chord::{key, shift, alt, multi, cmd, cmd_shift}`; the crate root
  no longer re-exports them (`cmd_chord` is gone). The `dock` and `input` features
  re-export their crates as `bevy_tempera::dock_core` and `bevy_tempera::input_core`.
- Relative luminance uses `bevy_color`.
- The unused `tracing` dependencies of the dock, settings and tree crates and the
  unused `serde` dependency of settings are dropped. The styled crate now packages
  its `assets/` (Inter and the chevron icons, OFL) so the packaged examples run.

### Removed

- `TemperaPlugin` (use `TemperaPlugins`), `Spring`, `EaseTween`, `RebuildRequested`, `ToastNodes`,
  `ActiveTab`, `repaint_chips` and `repaint_sidebar_hover`.
- `KeybindsPath`, `SavedKeybinds::load` / `save` / `storage_path`,
  `TemperaInputPlugin::new` / `at`, `WindowChromeInset` (the library no longer touches
  window chrome) and `SettingsLayout::scroll_speed` (Bevy's `ScrollArea` scrolls).
- The `widgets` feature of the input crate (now `bevy_tempera`'s `input` feature).

### Fixed

- Dock: a divider drag is written back into `DockLayout`, so `capture` saves the
  real sizes and later `DockCommands` edits no longer undo the drag.
- Input: shortcuts no longer fire while a text field has focus when they are the
  field's own input: bare-key and Shift-only chords, Ctrl/Cmd plus Z, Y, X, C, V, A,
  the arrow keys, Home, End, Backspace or Delete (editing, word movement and
  deletion), and Alt/Option chords on macOS. Other Ctrl/Cmd chords (Ctrl+S) still
  fire. Override with `DispatchWhileTyping { all: true, .. }` or the
  `FiresWhileTyping` marker; `DispatchWhileTyping::option_types_characters` sets the
  Alt rule per platform.
- Rustdoc builds without warnings under `-D warnings`. Every crate sets
  `#![warn(missing_docs)]` and documents its public items.
