# Changelog

## Unreleased: tooltip behaviour in `tempera-widgets`, placement by `Popover` (B3)

### What moved

The hover state machine, delay timer, open/close decision and placement now
live in `tempera_widgets::tooltip` (no theme dependency, no colours or sizes).
`tempera::tooltip` re-exports `Tooltip`, `TooltipHover`, `TooltipPopup`,
`TooltipPosition` and `TooltipSystems`, so those paths keep working. Appearance
(popup surface, text, keycap shortcut, arrow) stays in `tempera::tooltip` and
reacts to the new `TooltipOpened` entity event. `TemperaPlugins` adds
`TemperaWidgetsPlugin` first; `TooltipPlugin` adds it if you used it alone.

The popup is now a **child of the anchor** with Bevy's `Popover`
(`Top, Bottom, Right, Left` for `Auto`, then start/end alignments), `OverrideClip`
and a `GlobalZIndex`, and `AccessibilityNode` with `Role::Tooltip`. tempera's own
placement (`place_tooltip`, `choose_auto`, `sync_popup_positions`) and the
`PrimaryWindow` queries are gone. `aria-describedby` on the anchor is not set.

### Migration notes

- The anchor must be able to hold a child node. Wrap a bare `Text` or
  `ImageNode` in a container before giving it a `Tooltip`.
- `Tooltip.shortcut` is `Option<Vec<String>>` (display segments). The
  `.shortcut(chord)` builder is `TooltipShortcutExt::shortcut` (in the prelude);
  `.shortcut_chips(["⌘", "S"])` is inherent. Read a chord as `KbdChord(chips)`.
- `Tooltip::max_width` / `no_arrow` and the fields are now the optional
  `TooltipStyle { max_width, show_arrow }` component on the anchor.
- `TooltipPopup { target, position }` is `TooltipPopup { target, resolved }`;
  `resolved` is the side `Popover` chose, `None` until first layout.
- New: `TooltipOpened` / `TooltipClosed` (on the anchor), `TooltipOpen` (marker
  on the anchor while open), `placements()`.
- The popup is no longer clamped into the window; `Popover` picks the side
  with the least clipping.

## Unreleased: tabs on Bevy's `TabList` / `Tab` (B2)

### Migration notes

`tempera::tabs` no longer has its own selection state or activation plumbing.
Behaviour (click, Enter / Space, arrow keys, Home / End, roving tab index,
`InteractionDisabled`, accessibility roles) is Bevy's `bevy_ui_widgets`
`TabPlugin`, already part of `UiWidgetsPlugins` / `DefaultPlugins`.
`TemperaPlugins` now asserts it is present (it is not added for you).

- `spawn_tabs(commands, &style, labels, active)` keeps its signature and
  returns the `TabList` entity. Each tab is a direct child of it.
- The selection is Bevy's `SelectedTab(Option<Entity>)` on the strip, and Bevy
  marks the selected tab with `bevy::ui::Selected`. It is an entity, not an
  index. To get an index, find the tab among the strip's children that carry
  `Tab` (the indicator is also a child, so do not index `Children` directly).
- A user action emits `ValueChange<Option<Entity>>` from the strip (source =
  the strip, value = the tab). Activating the selected tab does not re-emit.
  It is applied by your code, or by `tablist_self_update`, which
  `TemperaSelfUpdatePlugin` now registers.

| Before | After |
|---|---|
| `TabsActive(i)` | `SelectedTab(Some(tab_entity))` |
| `TabTrigger { index }` (a `Button`) | `bevy::ui_widgets::Tab` |
| `TabsChangeRequested { tabs, index }` | `ValueChange<Option<Entity>>` (`source`, `value`) |
| `TabsChanged { tabs, active }` | none; observe `SelectedTab` changes |
| `tabs_self_update` | `tablist_self_update` (Bevy's) |

```rust
// opt in (or add TemperaSelfUpdatePlugin)
app.add_observer(tempera::self_update::tablist_self_update);

// or decide yourself
commands.entity(strip).observe(
    |on: On<ValueChange<Option<Entity>>>, mut commands: Commands| {
        commands.entity(on.source).insert(SelectedTab(on.value));
    },
);
```

### Removed

- `TabsActive`, `TabTrigger`, `TabsChangeRequested`, `TabsChanged` and
  `tempera::tabs::tabs_self_update`. Tabs are no longer `Button`s, so they no
  longer carry `Pressed`.

### Added

- Re-exports of Bevy's `TabList`, `Tab`, `SelectedTab`, `TabActivation` and
  `tablist_self_update` from `tempera::tabs` (and `TabList`, `Tab`,
  `SelectedTab` in the prelude). Set `TabList { activation: Automatic, .. }`
  for select-on-arrow-key.

## Unreleased: widgets propose, the app decides (B1)

### Migration notes

tempera's widgets no longer apply their own changes. A click, drag, pick or
keystroke emits a proposal (`ValueChange<T>`, or `TabsChangeRequested` for
tabs) and leaves the widget's state alone; the app decides. tempera registers
no self-update observer globally any more.

**To keep the old behaviour, add `TemperaSelfUpdatePlugin`** (it is not part of
`TemperaPlugins`). **Or handle `ValueChange` yourself**, for example to confirm
a change or keep the value in your own model:

```rust
use tempera::{TemperaPlugins, TemperaSelfUpdatePlugin};

// everything updates itself, as before
App::new()
    .add_plugins((TemperaPlugins, TemperaSelfUpdatePlugin));

// or per widget kind
use tempera::self_update::{checkbox_self_update, slider_self_update};
app.add_observer(checkbox_self_update).add_observer(slider_self_update);

// or decide yourself
commands.entity(checkbox).observe(|on: On<ValueChange<bool>>, mut commands: Commands| {
    if on.value {
        commands.entity(on.source).insert(Checked);
    } else {
        commands.entity(on.source).remove::<Checked>();
    }
});
```

The observers, also re-exported from `tempera::self_update`: `checkbox_self_update`
(checkbox, switch, multiple toggle group; Bevy's), `radio_self_update` (single
toggle group; Bevy's), `slider_self_update` (tempera's, see below),
`number_field_self_update`, `select_self_update`, `tabs_self_update`.

Do not register Bevy's own `bevy::ui_widgets::slider_self_update` next to a
number field: it inserts `SliderValue` on any entity named by a
`ValueChange<f32>`. tempera's `slider_self_update` only acts on sliders.

### Removed

- The globally registered `checkbox_self_update` (and the internal
  `CheckboxBehaviorPlugin`), `slider_self_update`, `radio_group_self_update`
  and tabs' `trigger_on_activate`. Without an opt-in observer, `Checked`,
  `SliderValue`, `TabsActive` and the number field and select values never
  change on user input.
- `tempera::button::Selected` (and the `prelude` one). Use `bevy::ui::Selected`,
  which `tempera::button` now re-exports under the same name; it is a unit
  marker with the same meaning.
- `tempera::select::ValueChange` (with its `label` field) and
  `tempera::number_field::NumberFieldValueChange`.

### Changed

- Number field: emits Bevy's `ValueChange<f32>`. Steppers send
  `is_final = true`; typing sends `is_final = false` per edit that parses to a
  new value, then `true` on Enter or when the text loses focus. Proposed values
  are clamped to `NumberFieldRange`. The field no longer writes or clamps
  `NumberFieldValue` itself. The text buffer shows what was typed; a malformed
  buffer, and the end of a committed edit, roll it back to the committed
  value's text.
- Select: emits `ValueChange<String>` carrying the option id (the label is no
  longer in the event; look it up in `SelectOptions`). `SelectValue` is no
  longer written on a pick. The display text now follows `SelectValue`, so
  writing it from the app updates the label too.
- Tabs: `TabsChangeRequested { tabs, index }` is the proposal. `TabsChanged` is
  emitted only by `tabs_self_update`, after it applies the change. Tabs are
  rebuilt on `TabList` in B2.
- `tempera::select::ValueChange`, `tempera::number_field::ValueChange`, and the
  slider, checkbox, switch and toggle group ones are now all
  `bevy::ui_widgets::ValueChange<T>`, so the `prelude` name clash is gone.

### Added

- `TemperaSelfUpdatePlugin`, `tempera::self_update`, `number_field_self_update`,
  `select_self_update`, `tabs_self_update`, `TabsChangeRequested`.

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
