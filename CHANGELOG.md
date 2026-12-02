# Changelog

## Unreleased: dock minimums in layout

### Changes

- **Behaviour change: `PaneMinSize` now holds during layout, not only while
  dragging.** The dock maps it onto each node's `min_width` / `min_height` along
  its split's axis (nested splits get the total of their children), so a window
  shrink stops a pane at its minimum like CSS `min-width` instead of squeezing it
  below. When the minimums cannot all fit, panes stay at their minimums and the
  dock root, which now has `Overflow::clip()`, clips the overflow. A hidden pane
  holds no minimum. Drag clamping uses the same values, so the two agree.

### Additions

- **`bevy_tempera_dock`: `DockMinSize(Vec2)`**, on the `DockRoot`: the smallest size
  the current layout needs (children's minimums plus visible dividers along a
  split, the largest across it). `Reflect`, kept up to date when a minimum, a
  pane's visibility or the tree changes. A host copies it into
  `Window::resize_constraints` (example in its docs); the dock never touches a
  window.

## Unreleased: theme tokens (Phase C step one)

### Additions

- **`bevy_tempera_theme`: `ThemeToken`, `ThemeBg`, `ThemeFg`, `ThemeBorder`.** A widget
  declares which palette slot paints a node (`ThemeBg(ThemeToken::Card)`) instead
  of copying the colour at spawn. `ThemeToken` has one variant per `ColorPalette`
  field and `ThemeToken::resolve(&palette)`. The components are immutable,
  `Reflect`, registered, and `#[require]` `BackgroundColor` / `TextColor` /
  `BorderColor`. `ThemePlugin` paints on `Insert` (no flash of the default
  colour) and `repaint_theme_tokens` repaints when `ColorPalette` changes,
  comparing before writing. Mirrors `bevy_feathers`' `ThemeBackgroundColor` and
  friends.

### Changes

- `separator`, `progress`, `card`, `setting_row` and `dialog` paint their static
  colours with these tokens, so their per-widget repaint systems are gone
  (`repaint_cards`, `repaint_dialog_surfaces` and the others were crate-private;
  `setting_row::systems` is removed). They now need `ThemePlugin`'s observers,
  which `TemperaPlugins` already adds. A bare `App` that spawns them without
  `ThemePlugin` gets default colours.
- `spawn_separator`'s `style` parameter is now unused (kept for signature
  compatibility).

## Unreleased: focus fixes

- **Closing a context menu restores the focus it found.** `MenuAnchor` is now
  spawned with `MenuFocusReturn(Option<Entity>)`, the entity focused when the menu
  opened. However the menu closes (Escape, item pick, press outside, a new menu
  replacing it) the focus goes back to it, or is cleared if it is gone; a focus
  that already moved elsewhere is left alone. Before, `InputFocus` stayed on the
  despawned popup, so the next Escape went to the window and never reached a dialog
  underneath. Submenus do not touch it.
- **Escape on a dropdown row returns focus to the trigger.** Bevy sends
  `FocusRoot` after `CloseAll` for Escape, with the popup as its source; the popup
  was already despawned so the event never reached the dropdown root and focus
  stayed on the despawned row. The shared `CloseAll` handling (dropdown and select)
  now refocuses the trigger itself before despawning the popup, whatever the event
  order.

## Unreleased: ECS idioms (E1)

### Breaking changes

- **`DialogDismissed`, `MenuItemActivated`, `MenuClosed` and `SubmitText` are
  `EntityEvent`s, not Messages.** Observe them (`app.add_observer(|on:
  On<MenuItemActivated>| ..)`, or `commands.entity(e).observe(..)`) instead of
  `MessageReader`. `DialogDismissed` targets the dialog root (`dialog`, still once
  per close). `SubmitText` was both; the Message half is gone. `MenuItemActivated`
  targets the row (`item`), and its `entity` field is renamed `origin` (matching
  `MenuItemSpec::origin`). `MenuClosed` is no longer a unit struct: it carries the
  closed `root` popup. `OpenContextMenu` stays a Message (a global request).
- **Tooltip anchor/popup link is a relationship.** `TooltipPopup { target }` is the
  source and `TooltipOpen` the (one-to-one) target, both maintained by Bevy;
  `TooltipOpen` is no longer inserted by hand and is read with `.popup()` (its
  field is private). The resolved side moved off `TooltipPopup.resolved` (a
  relationship component is immutable) to a new `TooltipSide(TooltipPosition)`
  component on the popup.
- **`#[component(immutable)]`** on id and spec components that are only replaced
  wholesale: `TreeId`, `TreeName`, `GroupId`, `ParentGroup`, `DefaultOpen`,
  `TooltipPosition`, `OptionId`, `SelectOptions`, `DropdownItems`,
  `SubmenuTimings`, `MenuAnchor`, `SubMenuOf`, `ButtonVariant`, `ButtonSize`,
  `ListRowId`, `SliderSize`, `SwitchSize`, `TextInputPlaceholder`,
  `TextInputVariant`, `ToggleGroupKind`, `ToggleItem`. Replace with `insert`
  instead of `get_mut`.
- `bevy_tempera_theme`: `Tokens` has a new `motion` field (see S1).

### Additions

- `Reflect` plus `#[reflect(Component/Resource/Event)]` and `register_type` on every
  public component, resource and event that lacked it, across all crates
  (`Base`, `Step`, `Scale` and the length newtypes are `reflect(opaque)`). The pure
  `bevy_tempera_tree` crate registers its types with the new, optional
  `TemperaTreePlugin`.
- `#[require(Hovered, EntityCursor = pointer())]` on `TemperaButton`,
  `TemperaCheckbox`, `Switch`, `ToggleItem` and `TreeRow`, replacing the lines in
  their spawn helpers.
- `CommandSystems` (`Query`, `Visibility`, `Focus`): the command palette's systems
  now run in these sets, each behind a change-based run condition (the styled
  repaint too), so an idle palette costs nothing per frame.
- `dismiss_on_outside_press` and the `CloseAll`/`FocusRoot` handling of `on_menu_event`
  were copied across dropdown, select and menu; they are now one generic observer
  in `bevy_tempera_widgets` (internal, no API change).

## Unreleased: CSS transitions replace `Spring` and `EaseTween` (S1)

### What changed

`bevy_tempera::anim` is now CSS `transition` semantics: fixed duration plus
cubic-bezier easing (`bevy::curve::CubicSegment::new_bezier_easing`), driven by
elapsed `Time` (frame-rate independent), retargeting from the current value, and
the CSS reversing shortening factor (reversing to the previous start takes
proportionally less time). `Spring`, `EaseTween`, `Lerpable` and
`SMOOTH_DURATION_SECS` are **deleted**.

- `Transition<T>` component (`T: Animatable`: `f32`, `Vec2`, `Color` mixed in
  Oklab, `Val`). `Transition::new(v)`, `::themed(v, &Motion)`,
  `.with_duration(secs)`, `.with_easing(Easing)`, `set_target`, `snap_to`,
  `finish`, `tick(dt)`, `value()`, `target()`, `is_running()`.
- `TransitionPlugin<T>` (one per animated type; use `add_transitions::<T>(app)`
  from a plugin to avoid double-adding) ticks them in `TransitionSystems`, behind
  a run condition, so idle frames cost nothing. Switch, checkbox and toast plugins
  add `TransitionPlugin<f32>` themselves.
- `ReducedMotion(bool)` resource: `true` makes every transition instant.
- New theme token `bevy_tempera_theme::Motion` (`Tokens::motion`): default
  `150ms cubic-bezier(0.4, 0, 0.2, 1)` (`Motion::STANDARD`); `Motion::EASE` is CSS
  `ease`.
- `SwitchStyle` gains a `tokens: Res<Tokens>` field (a `SystemParam`; only code
  constructing it by hand is affected).

### Migration notes

| before | after |
| --- | --- |
| `Spring::<f32>::new(v)` component | `Transition::<f32>::themed(v, &tokens.motion)` |
| `spring.target = x; spring.step(dt, k, damping)` | `if t.target() != x { t.set_target(x) }` (the plugin ticks it); compare first so the component is not marked changed |
| `spring.value` | `transition.value()` |
| `EaseTween::smooth(v)` / `tick(dt)` | `Transition::new(v)` (150 ms, standard easing) or `.with_duration(0.125)` |

Motion differs on purpose: springs overshoot-free but took 300-400 ms; the switch
thumb, checkbox glyph and toast slide now take 150 ms with the standard curve.

## Unreleased: relative luminance from `bevy_color` (S2)

- `bevy_tempera_theme`'s hand-rolled sRGB linearisation is replaced by
  `Color::to_linear().luminance()`; Bevy's `LinearRgba` luminance is the WCAG
  formula (0.2126 / 0.7152 / 0.0722 on linear RGB), and its sRGB threshold
  (0.04045) matches. Use `to_linear()` first: `Color::luminance` itself returns
  lightness for some variants (e.g. `Hsla`).
- New `bevy_tempera_theme::contrast_ratio(a, b)` (WCAG 2.x, 1..=21), since Bevy has
  none. No migration needed for existing code.

## Unreleased: shell moves (B8b): dock colours, input widgets, settings tabs

### What moved

- **Dock appearance is in `tempera`'s `dock` feature** (`bevy_tempera::dock`).
  `bevy_tempera_dock` no longer depends on `bevy_tempera_theme`; it lays out, resizes,
  persists, tracks page selection and reconciles sections, and emits state for a
  styled layer to paint: `Hovered` on every `Divider`, `Checked` + `Hovered` on
  every `PageChip`, `SectionRowLabel` and `RowHeight` on rows.
- **`bevy_tempera_input`'s `widgets` module is `bevy_tempera::input`** (feature `input`).
  `bevy_tempera_input` has no dependency on `tempera` at all.
- **Settings tabs are Bevy `TabList` / `Tab` / `SelectedTab`.** `ActiveTab` is
  deleted.
- **Directional navigation**: `bevy_tempera::directional::ArrowKeyNavigationPlugin`
  (opt-in) maps the arrow keys to `bevy_input_focus` directional navigation.

### Migration notes

Feature flags and paths:

| before | after |
| --- | --- |
| `bevy_tempera_input = { features = ["widgets"] }` | `tempera = { features = ["input"] }` |
| `bevy_tempera_input::widgets::*` | `bevy_tempera::input::*` |
| `bevy_tempera_input::widgets::TemperaInputWidgetsPlugin` (added by `TemperaInputPlugin`) | `bevy_tempera::input::TemperaInputWidgetsPlugin` (in `TemperaPlugins` under `input`; add it yourself otherwise) |
| (new) | `tempera = { features = ["dock"] }` and `bevy_tempera::dock::TemperaDockStylePlugin` (in `TemperaPlugins` under `dock`) |

Dock:

- `bevy_tempera_dock::DividerStyle { thickness, hover }` splits: the grab width is
  `bevy_tempera_dock::DividerThickness(f32)` (default 8); the hover colour is
  `bevy_tempera::dock::DividerStyle { hover }`. `bevy_tempera::dock::hover_tint` is public.
  The divider carries `Hovered` and is painted by `bevy_tempera::dock`.
- `bevy_tempera_dock::PageStripStyle` splits: `PageStripLayout { axis, thickness,
  icon_size, label_size, end_radius }` stays in `bevy_tempera_dock` (and is what
  `PageStrip` requires); `bevy_tempera::dock::PageStripStyle { selected, resting }`
  holds the optional colour overrides. `repaint_chips` is replaced by
  `sync_chip_selection` (writes `Checked`, in `DockChipSet`) and a styled painter.
- `bevy_tempera_dock::SectionStyle` moved to `bevy_tempera::dock::SectionStyle` (inserted
  on a `SectionStack` by the styled plugin if absent). `add_row(commands, metrics,
  palette, style, body, row)` is now `add_row(commands, body, row)`; `RowHeight` is
  a component. Without the styled plugin a control row uses a 24px fallback.
  `SectionStyle` is read as each body, row and label is built.
- Page-strip chips are focusable (`TabIndex(0)`), carry
  `AutoDirectionalNavigation`, and Enter or Space selects them.
- The `bevy_tempera_dock` `bevy` dependency gains `bevy_input_focus`.

Input:

- The moved types derive `Reflect` and are registered by
  `TemperaInputWidgetsPlugin`; `MenuSurface`, `MenuShortcutFor` and
  `TooltipShortcutFor` are `#[component(immutable)]`; `MenuLabel` requires
  `MenuItemMarker`; `KbdChord` derives `Reflect`.
- `bevy_tempera_input` loses its `widgets` feature and `dep:tempera`; the
  `menu_registry` example moved to `crates/tempera/examples` (needs `--features
  input`). Behaviour and ordering are unchanged: the resolver still runs before
  `TooltipSystems::Open`.

Settings:

- The selection is `SelectedTab` on the dialog's `SettingsSidebar` (a vertical
  `TabList`, `TabActivation::Automatic`), not `ActiveTab` on the dialog root.
  `SidebarEntry` requires `Tab`. Read and set it by id with the `SettingsTabs`
  `SystemParam` (`selected`, `is_selected`, `select`; an unknown id is ignored).
  `ActiveTab::resolve` is gone.
- **Self-update:** `TemperaSettingsPlugin` attaches Bevy's `tablist_self_update`
  to its *own* sidebar entity so the dialog works out of the box. It is scoped (the
  global observer would stamp every `TabList`). Insert `SettingsSelfUpdate(false)`
  before the dialog builds to receive proposals (`ValueChange<Option<Entity>>`
  from the sidebar) and decide yourself. The opt-out holds when the host also
  adds `TemperaSelfUpdatePlugin`: that plugin now registers tempera's own
  `tablist_self_update` (same behaviour as Bevy's), which skips a `TabList`
  carrying `SelfUpdateOptOut` (`bevy_tempera_widgets`, re-exported from
  `bevy_tempera::self_update`), and the settings sidebar carries it.
- Sidebar entries are repainted from `SelectedTab`/`Hovered` by one system
  (`repaint_sidebar_hover` is gone).

Directional navigation:

- Verified against 0.20: `bevy_input_focus::directional_navigation` is a framework
  with no key binding and is not in `DefaultPlugins`; the host adds
  `DirectionalNavigationPlugin`. tempera adds the helper
  `bevy_tempera::directional::ArrowKeyNavigationPlugin` (not in `TemperaPlugins`), which
  moves focus on arrow keys for focused entities carrying
  `AutoDirectionalNavigation`, leaving a `Tab` its own list's axis. The settings
  sidebar entries and dock chips carry the marker. A `TabList` already handles
  arrows along its axis, so the sidebar needs no extra wiring.
- The layering test now also checks `bevy_tempera_dock` and `bevy_tempera_input` with
  `--all-features`.

## Unreleased: shell on the ECS (B8a): `bevy_tempera_dock`, `bevy_tempera_input`, `bevy_tempera_settings`

### Fixed

- **Dock: a divider drag is no longer lost.** The drag wrote the live
  `PaneSize`/`Node` but never `DockLayout`, so `DockLayout::capture` saved stale
  sizes and any later `DockCommands` edit rebuilt from the tree and undid the
  drag. The live `PaneSize` and `PaneVisibility` are now written back into
  `DockLayout` after every change (bypassing change detection, so a drag does not
  rebuild the tree mid-drag; see `sync.rs`). A host that saves on
  `DockLayout` change should save on its own cadence, or call `capture`.
- **Input: shortcuts no longer fire while typing.** Bare-key and Shift-only
  chords are skipped while `InputFocus` is on an entity with `EditableText`
  (which `TextInput` requires). Ctrl, Cmd and Alt chords still dispatch.
  Override globally with `DispatchWhileTyping(true)` or per command with the
  `FiresWhileTyping` marker (for example `Escape`). `bevy_tempera_input` now enables
  Bevy's `bevy_input_focus` and `bevy_text` features.

### Migration notes

- **`When`** keeps `When::new(cond)`, but the condition is now a one-shot system
  registered with `World::register_system` at first evaluation and run with
  `run_system` (unregistered when the `When` is removed, replaced or despawned).
  `When::initialize` and `When::eval` are removed: evaluate with
  `bevy_tempera_input::condition::passes(world, entity)`. Conditions using `Changed<T>`
  now see the window between their own runs.
- **Commands register through `CommandId`'s insert/discard hooks**, so
  `Commands::spawn` and `World::spawn` register like `App::spawn_command`
  (duplicates are still refused). `CommandId` is immutable. The
  `unregister_despawned_commands` observer is gone.
- **Dispatch is gated** by `dispatch_has_work` (a key went down, or a held claim
  is outstanding) and dock sections by `sections_need_reconcile`; both no longer
  run as exclusive systems every frame.
- **Dock `Boundaries`** is now a read-only `SystemParam` over a per-pane
  `PaneBoundary(f32)` component (written with `set_if_neq`, removed when the pane
  measures zero). `Boundaries::set` and `remove` are gone: an overlay spawns
  `(PaneId, PaneBoundary)` instead.
- **`RebuildRequested` is deleted**; `DockLayout` change detection is the trigger.
  `PaneRegistry` is maintained by `On<Insert/Discard<PaneId>>` observers (so replacing an id re-registers it).
- **`PageStrip(Entity)` is a relationship** (target `PageStrips` on the pane).
  `PageChip` no longer has a `pane` field: the pane is the parent strip's
  `PageStrip` target. `reconcile_chips` also reacts to `PageLabel`, `PageIcon`
  and `ChildOf` changes and keeps unchanged chips.
- **Settings `build_settings`** runs only when a tab, sidebar entry or body
  changed (`settings_need_build`).
- **Immutable ids:** `PaneId`, `PageId`, `SectionId`, `TabId`, `SidebarEntry`,
  `CommandId` are `#[component(immutable)]`: replace by inserting a new value.
- **Reflection:** the components and resources of these three crates derive
  `Reflect` and are registered by their plugins (closures such as `OnPress` and
  theme-typed fields of `SectionStyle` are `#[reflect(ignore)]`). The
  `bevy_tempera_input` `widgets` module is covered with its move in B8b.

## Unreleased: toast, number field and card behaviour in `bevy_tempera_widgets` (B7)

### What moved

Behaviour is in `bevy_tempera_widgets::{toast, number_field, card}` (no theme
dependency), re-exported from `bevy_tempera::{toast, number_field, card}`, so paths
keep working. `tempera` keeps the appearance. Every new or moved component,
resource and event derives `Reflect` and is registered.

- **Toast.** State, lifetime clock, `ProgressToast` / `progress` / `complete`,
  `ToastSpec`, the queue (`ToastStack`: `max` and the oldest-first `order`) and
  the expiry decision are `bevy_tempera_widgets::toast`. Error toasts are `Alert`
  (assertive) and the rest `Status` (polite) for assistive technology.
- **Number field.** Value, range, step, precision, the steppers, the
  buffer-to-value parse/clamp, the Enter/blur commit with rollback,
  `is_partial_number` and the spin-button accessibility (value, min, max, step)
  are `bevy_tempera_widgets::number_field`. The styled spawn stays in `tempera`.
- **Card.** The header is a Bevy `Checkbox` (`Checked` = expanded) and proposes
  `ValueChange<bool>`. A small always-on system mirrors the header's `Checked`
  onto the body's `Display` and onto the header's accessible `expanded`; that is
  presentation of state, not policy. Chevron art and appearance stay in `tempera`.

### Migration notes

- **Toasts no longer vanish on their own.** When a toast's time is up it fires
  `ToastExpired` on its entity (once) and stays. A close click or eviction by the
  cap fires `ToastDismissed { reason }`. Either handle them yourself, or add
  `TemperaSelfUpdatePlugin` (or `toast_self_update` and
  `toast_dismiss_self_update`) to despawn the toast on either event.
  `examples/toast.rs` adds the plugin. Two observers, not one, because an
  observer watches one event type.
- **Toast close button.** Dismissible toasts (the default) now show a close
  button; `ToastSpec::dismissible(false)` removes it.
- **The stack is no longer positioned from the primary window.** Toasts are
  children of one absolutely positioned `ToastStackRoot` at the corner named by
  `ToastConfig::position`; each is offset by the measured `ComputedNode` height
  of the toasts newer than it. The slide motion is unchanged (still a `Spring`).
- `ToastConfig::max_toasts` is now `ToastStack::max` (a resource of the
  behaviour crate). An evicted toast fires `ToastDismissed` with
  `ToastDismissReason::Evicted` instead of being despawned.
- **The toast entity is its own card node.** `ToastNodes` is removed (the toast
  entity carries the `Node`; the message, title and progress fill are found by
  the `ToastMessageText` / `ToastTitleText` / `ToastProgressFill` markers).
  Despawning the toast removes everything.
- `ToastPosition` stays in `tempera`; `ToastVariant`, `ToastDuration` and
  `ToastState` are now immutable components: insert a new one rather than
  mutating in place.
- **`CardExpanded` and `CardState` are removed.** Expanded is `Checked` on the
  card's header (`CardParts::header`, new). `spawn_card` takes `expanded: bool`
  instead of `CardState`. To react to a click, observe `ValueChange<bool>` on the
  header and write `Checked`, or add `TemperaSelfUpdatePlugin` /
  `checkbox_self_update`; **without one a card no longer collapses on click.**
- `CardChevron` is now a plain marker: it finds its state through its parent
  header, not a stored `Entity`.
- `Card`, `CardHeader` and `CardBody` are now `bevy_tempera_widgets::card`'s.
- `NumberFieldInput` (new marker) goes on the field's `EditableText` entity; the
  commit on Enter is now the behaviour's own (it no longer waits for
  `SubmitText`, which is still sent). `NumberFieldRange`, `NumberFieldStep` and
  `NumberFieldPrecision` are immutable components.
- `TemperaSelfUpdatePlugin` now also registers the toast observers.

## Unreleased: command palette behaviour in `bevy_tempera_widgets` (B6)

### What moved

Behaviour is in `bevy_tempera_widgets::command` (no theme dependency), re-exported
from `bevy_tempera::command`. `tempera` keeps the appearance: surface, rows, section
headers, kbd chips, the highlight colours and the match emphasis.

- **The palette no longer filters.** Typing fires `ValueChange<String>` (the
  query, `is_final = false`) on the `Command` root and stores it in
  `CommandQuery`. Which items show, and in what order, is the app's. The
  palette ships no matcher, not even a plain one (design rule 3).
- **Hiding.** The app marks an item `CommandHidden`. Hidden items take no
  space, are skipped by Up/Down, and a group with no visible item hides; with no
  visible item the `CommandEmpty` placeholder shows. Reorder by reordering
  children; navigation follows tree order.
- **Match emphasis.** The app may attach `MatchRanges(Vec<Range<usize>>)` (byte
  ranges into `CommandItem::label`) and the styled layer draws those characters
  bold (underlined too when `FontHandle::bold` is not set, as a regular-weight
  font does not show bold).
- **Highlight.** Bevy's `Selected` replaces `CommandSelection` (removed).
  Exactly one visible, enabled item has it; when it becomes hidden the first
  visible item takes it. The first item is now highlighted from the start.
- **Activation** is unchanged: Enter or click fires `CommandActivated`.
- **Accessibility.** The input is a `ComboBox` whose `active_descendant` (and
  Bevy's `ActiveDescendant`) follows the highlight; the list is a `ListBox`;
  items are `ListBoxOption`s with label, `selected` and `disabled`.
- `focus_input_on_show` moved with it; it finds the field by the new
  `CommandInput` marker.

### Migration notes

Apps must handle the query or their palette will show every item whatever is
typed. The whole of a case-insensitive substring filter:

```rust
commands.entity(palette).observe(
    |on: On<ValueChange<String>>, items: Query<(Entity, &CommandItem)>, mut commands: Commands| {
        for (e, item) in &items {
            if item.label.to_lowercase().contains(&on.value.to_lowercase()) {
                commands.entity(e).remove::<CommandHidden>();
            } else {
                commands.entity(e).insert(CommandHidden);
            }
        }
    },
);
```

`examples/command.rs` shows a subsequence matcher that also sets `MatchRanges`.

- `CommandItem` is now `{ id, label, keywords, disabled }` (the private
  `search_text` is gone). `CommandItemSpec` gains `keywords` (for the app's
  matcher; the palette ignores them) and its `shortcut` field is display
  segments (`Option<Vec<String>>`, not `KbdChord`). The `shortcut(..)` builder
  still takes anything convertible to a `KbdChord`, now through
  `CommandItemSpecExt` (in the prelude; import it if you do not use the prelude).
- `CommandSelection` is removed: query `Has<Selected>` on the items.
- The palette root and `CommandPlugin` need `TemperaWidgetsPlugin`;
  `CommandPlugin` adds it if missing.

## Unreleased: select and dropdown on `MenuButton` + `MenuPopup` (B5)

### The choice

Both are built the Feathers way (`bevy_feathers` `select.rs` / `menu.rs`), per
the owner's decision: Bevy `MenuButton` + `MenuPopup`, placed by `Popover`
against the trigger. A select's options are a Bevy `ListBox` of `ListItem`s; a
dropdown's rows are the shared menu rows. Neither goes through
`OpenContextMenu` / `MenuRequest` any more; that stays for cursor-anchored
context menus with submenus.

### What moved

Behaviour is in `bevy_tempera_widgets::select` and `bevy_tempera_widgets::dropdown` (no
theme dependency), re-exported from `bevy_tempera::select` / `bevy_tempera::dropdown_menu`.
`tempera` keeps the appearance: trigger, popup surface, rows, highlight.

- **Structure.** The root (`Select` / `Dropdown`) wraps a `SelectButton` /
  `DropdownButton` (a Bevy `MenuButton`) and, while open, a popup (a Bevy
  `MenuPopup`, `Popover` child of the root, `OverrideClip`, `GlobalZIndex`).
  Placement is below the control, flipping above at the render target's edge;
  there is no anchor arithmetic, no `ComputedUiTargetCamera` passing and no
  window query. The root, not the button, parents the popup, as in Feathers.
- **Select.** The options are a `ListBox`; the current value is Bevy's `Selected`
  on its `ListItem`, and the list box's `ActiveDescendant` starts on it, so it
  opens with the current value highlighted. Arrow keys, Home, End, Enter, Space
  and click are the list box's. A pick fires `ValueChange<String>` (the option id,
  from the `OptionId` on the row) on the select; `SelectValue` is untouched
  unless the app, or `select_self_update`, writes it. The `✓`/space label hack
  and `on_menu_item_activated` are gone (the selected row shows a trailing check
  as its own element).
- **Dropdown.** Opens against its trigger. Activating a row sends
  `MenuItemActivated` and closes it.
- **Accessibility.** `SelectButton` is `Role::ComboBox` (`has_popup = ListBox`,
  `expanded`, `value` = current label); the popup's list box is `ListBox`, rows
  are `Role::ListBoxOption` with label and `selected`. `DropdownButton` has
  `has_popup = Menu` and `expanded`.
- **Dismissal.** Escape, focus loss (Bevy) and a press of any button outside.

### Bevy gaps

- `ListBox` has no type-ahead, so none here.
- Bevy's `MenuFocusState::Opening` needs rows to be inherited-visible and closes
  the popup if that is not yet true; the select takes the focus with `AutoFocus`
  on the list box and `MenuFocusState::Open` instead.
- `ListBox` does not handle Escape; `bevy_tempera_widgets::select` does.

### Migration notes

- `spawn_select` returns the root as before, but the root is now a frame whose
  child is the button; the display text and chevron are under the button.
  `Select`, `SelectValue`, `SelectOptions`, `SelectOption`, `select_self_update`
  are the same names, now defined in `bevy_tempera_widgets::select`.
- `spawn_dropdown` returns the **root** (`Dropdown` with `DropdownItems`), not
  the button; the button is its child (`DropdownButton`). `DropdownTrigger` is
  gone. Listen for `MenuItemActivated` as before.
- `OpenContextMenu` is no longer how a select or dropdown opens; hosts that
  opened a dropdown by writing a request should activate the `DropdownButton`
  (`commands.trigger(Activate { entity })`).
- New: `SelectPopupOpened`, `DropdownPopupOpened`, `OptionId`, `SelectListBox`,
  `insert_option_behavior`, `select_placements`, `dropdown_placements`.

## Unreleased: context menu on `Popover`, submenus in `bevy_tempera_widgets` (B4)

### What moved

Menu behaviour now lives in `bevy_tempera_widgets::menu` (no theme dependency, no
colours or sizes): the request model (`MenuRequest`, `MenuItemSpec`,
`OpenContextMenu`), `MenuItemActivated` / `MenuClosed`, `TemperaMenuItem`,
`HasSubMenu`, `SubMenuOf`, `MenuRootMarker`, the hover timers and the
accessibility nodes. `bevy_tempera::context_menu` re-exports all of them, so
existing paths keep working, and keeps the appearance: surface, rows, labels,
shortcut chips, highlight, `MenuTokens`. `TemperaPlugins` adds
`TemperaWidgetsPlugin` right after `TemperaCorePlugin`; `ContextMenuPlugin` adds it if you used it alone.

- **Placement is Bevy's `Popover`.** A menu opens at a point: a zero-size
  absolutely positioned `MenuAnchor` is spawned as a UI root of the request's
  render target and the `MenuPopup` is its child, with placements below-start,
  below-end, above-start, above-end and a 4px window margin. It flips left and
  up at the edges. `place_anchor`, `estimate_height`, `WINDOW_PADDING`, every
  `PrimaryWindow` query and the `FrameCount` trick are gone; the menu is
  `OverrideClip` and `GlobalZIndex`, as the tooltip is.
- **Dismissal.** Bevy's focus-loss dismissal and Escape are live (the root is
  `MenuFocusState::Open`; before it was `Closed`, so Bevy's check never ran).
  `dismiss_on_outside_right_click`, which read `ButtonInput<MouseButton>` and
  the window, is a picking observer: a `PointerPress` of any button outside the
  menu tree sends `MenuAction::CloseAll`. Closing despawns the anchor and with
  it every submenu.
- **Submenus.** A row with children opens a `Popover` child of the row after
  `SubmenuTimings::open` (100ms) of hover, right of the row and falling back to
  the left, and closes `SubmenuTimings::close` (150ms) after the pointer leaves
  the row and the submenu. Moving to a sibling row closes it at once. Click,
  Arrow Right, Enter and Space open it now; Arrow Left returns to the row.
  The timings are a component on the root popup (`MenuRequest::timings`), not
  theme tokens. `SubMenuOf` is now a relationship with target `OpenSubMenu`.
- **Accessibility.** Submenus are `MenuPopup`s (`Role::MenuListPopup`). A row
  with children is `Role::MenuItem` with `has_popup = Menu`, and `expanded`
  follows whether the submenu is open.

### Where Bevy's menu and submenus disagree, and the fix

Bevy's `menu_on_lose_focus` sends `CloseAll` from any `Open` popup that does
not contain the focus (it carries a TODO for submenus). Two choices keep that
from closing the tree: a submenu popup is a child of its row, so focus inside it
is still inside the root's subtree; and a submenu keeps `MenuFocusState::Closed`
so Bevy never manages its focus (moving focus back to the parent row would
otherwise close everything). Keyboard focus into and out of a submenu is done in
`bevy_tempera_widgets::menu`. Closing a submenu that holds the focus first moves the
focus to its row. Bevy's popup-focus system also needs `InheritedVisibility`, so
the focus request retries for a few frames after the rows spawn.

### Migration notes

- `MenuRequest` has two new fields, `camera: Option<Entity>` (the render
  target to open on; `None` is the default UI camera) and `timings`. Build it
  with `MenuRequest::new(anchor, items)` (`.on_camera(entity)`); struct
  literals need the new fields. `select` and the dropdown pass the trigger's
  `ComputedUiTargetCamera`. `anchor` is in the target's UI space.
- `MenuItemSpec.shortcut` is `Option<Vec<String>>` (display segments), as
  `Tooltip.shortcut` is. The `.shortcut(chord)` builder is
  `MenuItemShortcutExt::shortcut` (in the prelude, and `bevy_tempera::context_menu`);
  `.shortcut_chips(["⌘", "S"])` is inherent. Read a chord as `KbdChord(chips)`.
- `MenuRootMarker` has no `opened_at_frame` field. `SubMenuChild` is gone:
  `Hovered` on a row already covers its submenu.
- The popup is a descendant of the anchor, not a root node. Rows no longer
  carry Bevy's `Button` (a row is a `MenuItem`; both together could activate
  twice).
- New: `MenuLevelOpened` (entity event on each popup, carries the items; the
  styled layer reacts to it), `MenuAnchor`, `SubmenuTimings`, `OpenSubMenu`,
  `insert_item_behavior`, `root_placements` / `submenu_placements`.
- The host must have Bevy's `MenuPlugin` and `PopoverPlugin` (both are in
  `UiWidgetsPlugins`, which `DefaultPlugins` adds).

## Unreleased: tooltip behaviour in `bevy_tempera_widgets`, placement by `Popover` (B3)

### What moved

The hover state machine, delay timer, open/close decision and placement now
live in `bevy_tempera_widgets::tooltip` (no theme dependency, no colours or sizes).
`bevy_tempera::tooltip` re-exports `Tooltip`, `TooltipHover`, `TooltipPopup`,
`TooltipPosition` and `TooltipSystems`, so those paths keep working. Appearance
(popup surface, text, keycap shortcut, arrow) stays in `bevy_tempera::tooltip` and
reacts to the new `TooltipOpened` entity event. `TemperaPlugins` adds
`TemperaWidgetsPlugin` right after `TemperaCorePlugin`; `TooltipPlugin` adds it if you used it alone.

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

`bevy_tempera::tabs` no longer has its own selection state or activation plumbing.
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
app.add_observer(bevy_tempera::self_update::tablist_self_update);

// or decide yourself
commands.entity(strip).observe(
    |on: On<ValueChange<Option<Entity>>>, mut commands: Commands| {
        commands.entity(on.source).insert(SelectedTab(on.value));
    },
);
```

### Removed

- `TabsActive`, `TabTrigger`, `TabsChangeRequested`, `TabsChanged` and
  `bevy_tempera::tabs::tabs_self_update`. Tabs are no longer `Button`s, so they no
  longer carry `Pressed`.

### Added

- Re-exports of Bevy's `TabList`, `Tab`, `SelectedTab`, `TabActivation` and
  `tablist_self_update` from `bevy_tempera::tabs` (and `TabList`, `Tab`,
  `SelectedTab` in the prelude). Set `TabList { activation: Automatic, .. }`
  for select-on-arrow-key.

## Unreleased: widgets propose, the app decides (B1)

> **Superseded by B2 for tabs.** `TabsChangeRequested`, `TabsChanged`,
> `TabsActive`, `TabTrigger` and `tabs_self_update` named below were replaced by
> Bevy's `TabList` / `Tab` / `SelectedTab`, `ValueChange<Option<Entity>>` and
> `tablist_self_update` (see "tabs on Bevy's `TabList` / `Tab` (B2)" above). The
> rest of this section stands.

### Migration notes

tempera's widgets no longer apply their own changes. A click, drag, pick or
keystroke emits a proposal (`ValueChange<T>`, or `TabsChangeRequested` for
tabs) and leaves the widget's state alone; the app decides. tempera registers
no self-update observer globally any more.

**To keep the old behaviour, add `TemperaSelfUpdatePlugin`** (it is not part of
`TemperaPlugins`). **Or handle `ValueChange` yourself**, for example to confirm
a change or keep the value in your own model:

```rust
use bevy_tempera::{TemperaPlugins, TemperaSelfUpdatePlugin};

// everything updates itself, as before
App::new()
    .add_plugins((TemperaPlugins, TemperaSelfUpdatePlugin));

// or per widget kind
use bevy_tempera::self_update::{checkbox_self_update, slider_self_update};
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

The observers, also re-exported from `bevy_tempera::self_update`: `checkbox_self_update`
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
- `bevy_tempera::button::Selected` (and the `prelude` one). Use `bevy::ui::Selected`,
  which `bevy_tempera::button` now re-exports under the same name; it is a unit
  marker with the same meaning.
- `bevy_tempera::select::ValueChange` (with its `label` field) and
  `bevy_tempera::number_field::NumberFieldValueChange`.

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
- `bevy_tempera::select::ValueChange`, `bevy_tempera::number_field::ValueChange`, and the
  slider, checkbox, switch and toggle group ones are now all
  `bevy::ui_widgets::ValueChange<T>`, so the `prelude` name clash is gone.

### Added

- `TemperaSelfUpdatePlugin`, `bevy_tempera::self_update`, `number_field_self_update`,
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
use bevy_tempera::TemperaPlugins;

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
- `bevy_tempera_dock` and `bevy_tempera_input` add no Bevy plugins and needed no change.

### Added

- `bevy_tempera::TemperaCorePlugin`, first in `TemperaPlugins`: adds nothing, asserts
  the prerequisites above.

### Changed

- `tempera`'s `bevy` dependency no longer enables `bevy_winit`, `x11`,
  `wayland`, `system_clipboard` or `bevy_render`; windowing and clipboard are the
  host's choice. Examples and tests get them from the dev-dependency.

## Unreleased: crate split (A1)

### Added

- New crate `bevy_tempera_widgets` (lib `bevy_tempera_widgets`): the unstyled behaviour
  layer, modelled on `bevy_ui_widgets`. It depends on `bevy` only and has an
  empty `TemperaWidgetsPlugin`; behaviour moves in over later changes. See
  `docs/design/002-bevy-native-architecture.md`.
- `bevy_tempera::TemperaPlugins`, a `PluginGroup` (modelled on `UiWidgetsPlugins`)
  that adds `ThemePlugin` first and then every widget plugin.
- `bevy_tempera::TemperaSystems` (`Tokens`, `Repaint`, `Sync`, `Command`,
  `ContextMenu`), public system sets for ordering against tempera's `Update`
  systems. Membership only; no new ordering.
- A workspace layering test (`crates/bevy_tempera_widgets/tests/layering.rs`):
  `bevy_tempera_widgets`, `bevy_tempera_tree` and `bevy_tempera_input` must not depend on
  `bevy_tempera_theme` or `tempera`, and `bevy_tempera_theme` must not depend on `tempera`.

### Changed

- Package `bevy_tempera_widgets` renamed to `tempera` (see migration notes below).

## Unreleased: Bevy 0.20 migration

### Migration notes

- **Package `bevy_tempera_widgets` is now `tempera`.** The styled widget crate moved
  to `crates/tempera`. Its library name was already `tempera`, so `use
  bevy_tempera::...` is unchanged; only `Cargo.toml` dependency lines that named the
  package `bevy_tempera_widgets` (or `package = "bevy_tempera_widgets"`) must change to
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
- **`bevy_tempera_dock::window_chrome::WindowChromeInset` removed.** The library no
  longer touches window chrome or reserves a macOS traffic-light inset. Apply
  your own leading padding in the host app if you use a transparent title bar.
- **`SettingsLayout::scroll_speed` removed.** Scrolling is handled by Bevy's
  `ScrollArea`; tune scrolling through Bevy's scroll settings instead.
- **`TooltipShortcutFor` moved** from `bevy_tempera::tooltip` to
  `bevy_tempera_input::widgets` (feature `widgets`). `TemperaInputPlugin` now adds
  `TemperaInputWidgetsPlugin` automatically under that feature.
- The command palette focuses its input, and a dialog focuses its card,
  whenever it becomes visible. Escape closes a dialog through Bevy
  `ModalDialog`'s `RequestClose`, which tempera reports as `DialogDismissed`.
