# Bevy-native architecture

**Status:** accepted (2026-12-02)
**Scope:** every crate in the workspace
**Naming:** the crates were published as `bevy_tempera*`; before first publication they were named `tempera*` (this document's history uses the final names throughout).

## The rule

Mirror Bevy 0.20's own UI split, including its names:

| Bevy | bevy_tempera family | Owns |
|---|---|---|
| `bevy_ui` / `bevy_ui_render` | (used as-is) | layout, drawing |
| `bevy_ui_widgets` — "unstyled common widgets" | **`bevy_tempera_widgets`** | behaviour Bevy lacks: state markers, input handling, events, accessibility. No colours, no sizes, no theme dependency. |
| `bevy_feathers` — styled widgets | **`bevy_tempera`** (package and lib) | appearance: palette, tokens, `StyledNode`, motion |

Bevy owns what a widget *does*; tempera owns what it *looks like*, plus the
behaviour Bevy does not have yet (tooltip delay, submenus, command palette,
toasts, number field).

### Behaviour rules (from `bevy_ui_widgets`)

1. **Prefer Bevy.** If `bevy_ui_widgets`, `bevy_input_focus`, `bevy_picking`,
   `bevy_a11y` or `bevy_color` has it, use it and delete ours. Reuse Bevy's
   state markers (`Checked`, `Selected`, `Pressed`, `Hovered`,
   `InteractionDisabled`) before inventing one.
2. **Widgets propose, the app decides.** A widget emits `Activate` /
   `ValueChange<T>` / its own entity event and never applies the change
   itself. Applying is an opt-in `*_self_update` observer the app adds — never
   registered globally by tempera.
   *Exception, app-shell compositions:* `bevy_tempera_settings` attaches Bevy's
   `tablist_self_update` to **its own sidebar entity only**, so the settings
   dialog works out of the box. It is scoped (never global) and can be opted out
   with `SettingsSelfUpdate(false)`, which also holds against a host-wide
   `TemperaSelfUpdatePlugin` through the `SelfUpdateOptOut` marker.
3. **No app policy in widgets.** Matching, sorting, persistence, file I/O and
   window chrome belong to the app. (Example: the command palette emits the
   query and the app filters; the palette ships no matcher.)
4. **No primary-window queries.** Placement goes through Bevy `Popover`, which
   is render-target relative.
5. **Accessibility** (`AccessibilityNode`) is part of behaviour and lives in
   `bevy_tempera_widgets`.

### Plugin rules (from `UiWidgetsPlugins` / `FeathersPlugins`)

- tempera never adds a Bevy plugin on the host's behalf. `DefaultPlugins`
  already contains `UiWidgetsPlugins`, input focus and dispatch; the host adds
  `TabNavigationPlugin`, `CursorIconPlugin` and `SvgPlugin` (Feathers adds the
  first two unguarded, so tempera adding them can panic).
- One `TemperaPlugins` `PluginGroup`; `TemperaThemePlugin` is added only there.
- Public `TemperaSystems` sets so hosts can order against tempera.
- Library crates enable only the Bevy features they use; platform features
  (`bevy_winit`, `x11`, `wayland`) are dev-dependencies.

### Crate graph (target)

```
bevy ─┬─ bevy_tempera_theme      tokens only
      ├─ bevy_tempera_widgets    unstyled behaviour (no bevy_tempera_theme)
      ├─ bevy_tempera_tree       pure visible-rows model (no bevy_ui)
      ├─ bevy_tempera_input      commands, chords, When (no UI)
      ├─ bevy_tempera_dock       layout tree, resize, drag, persistence
      └─ tempera            styled; optional `dock` / `input` features
           └─ bevy_tempera_settings
```

Enforced by a `cargo metadata` layering test and per-widget tests that run
`bevy_tempera_widgets` with no theme plugin.

## Decisions taken along the way

- **Animation matches CSS**, not springs: one `Transition` component — fixed
  duration + cubic-bézier (`CubicSegment::new_bezier_easing`), retarget from
  the current value, CSS's reversing-shortening rule on reversal, driven by
  elapsed time. Default token `150ms cubic-bezier(0.4, 0, 0.2, 1)`; a
  reduced-motion flag makes it instant. `Spring` and `EaseTween` go.
- **Card collapse** is Bevy `Checkbox`/`Checked` (as Feathers'
  `disclosure_toggle`).
- **Luminance** comes from `bevy_color` (`to_linear().luminance()`).
- **Directional (arrow-key) navigation** for toolbars/sidebars uses
  `bevy_input_focus::directional_navigation`.
- **Kept ours after checking:** the command/chord registry (`bevy_enhanced_input`
  is game-action oriented), serde-only persistence, tree/dock/toast (no
  maintained crates), `bevy_resvg`.

## Review of this plan (pressure test)

- *Is a new crate worth it?* Yes: a module boundary is not enforced by
  anything, and today `ColorPalette` is reachable from every widget's
  components. A crate makes a palette read in behaviour a compile error.
- *Renaming the old styled-widget package to the styled crate, `bevy_tempera`,
  changes what the old package name means.* Accepted: breaking release, and the
  library name was already the styled crate's.
- *Removing global self-update observers silently stops checkboxes/sliders/tabs
  updating in hosts that relied on it.* Mitigation: a `TemperaSelfUpdatePlugin`
  that registers all of them in one line, plus a CHANGELOG migration note.
- *Asserting host prerequisites breaks tests built on `MinimalPlugins`.*
  Tests add the Bevy plugins explicitly; the assert message names them.
- *`Popover` is parent-relative, so an `Overflow::clip` ancestor clips
  tooltips.* Verify first in the tooltip PR; parent the popup to a root if so.
- *Bevy menus close on focus loss; right-click does not move focus.* Keep a
  small pointer-press observer for outside right-clicks.
- *BSN changed between 0.19 and 0.20 and will change again.* Phase C stays
  last and is re-evaluated before it starts.

## Pull requests

Stacked, each buildable and tested on its own.

**Phase A — shape**
1. A1: rename the styled-widget package to `bevy_tempera` (dir `crates/bevy_tempera`);
   create the unstyled `bevy_tempera_widgets` crate skeleton and the layering test;
   add `TemperaPlugins` and `TemperaSystems`.
2. A2: stop adding Bevy plugins (startup assert instead), remove per-widget
   `ThemePlugin` adds, trim Cargo features, optional `dock`/`input` features.

**Phase B — behaviour onto Bevy / into `bevy_tempera_widgets`**
3. B1: self-update opt-in (`TemperaSelfUpdatePlugin`), Bevy `Selected`,
   `radio_self_update`, `ValueChange<T>` for number field and select.
4. B2: tabs on `TabList`/`Tab`.
5. B3: tooltip — state machine to `bevy_tempera_widgets`, placement via `Popover`,
   a11y.
6. B4: context menu — placement/dismissal via `Popover`; submenus to
   `bevy_tempera_widgets`.
7. B5: dropdown and select on `MenuButton` + `MenuPopup` + `ListBox`.
8. B6: command palette — behaviour to `bevy_tempera_widgets`, query event (no
   matcher), a11y.
9. B7: toast, number field, card (on `Checkbox`) — behaviour to
   `bevy_tempera_widgets`, a11y.
10. B8: dock colours to `bevy_tempera`, `bevy_tempera_input`'s widgets module to
    `bevy_tempera`, settings on `TabList`, directional navigation.

**Side PRs (independent)**
- S1: CSS-style `Transition` replaces `Spring`/`EaseTween`.
- S2: `bevy_color` luminance in `bevy_tempera_theme`.

**Phase C — BSN** (re-evaluate first): token theme layer (`ThemeBackgroundColor(Token)`),
then styled widgets as `bsn!` scenes, leaf widgets first.

- *C0, token theme layer — done, then moved onto Feathers.* `bevy_tempera_theme`
  publishes `ColorPalette` (the typed source of truth) into `bevy_feathers`' `UiTheme`
  under `ThemeToken` string keys (`theme::tokens`; four are Feathers' own keys), and
  nodes paint with Feathers' `ThemeBackgroundColor`/`ThemeBorderColor`/`ThemeTextColor`,
  repainted by `FeathersCorePlugin`, which `TemperaPlugins` asserts. Migrated: `separator`, `progress`, `card`, `setting_row`, `dialog`.
  Deliberately not migrated: `kbd` (caps carry caller-owned colours via
  `KbdColors`/`KbdCustomColors`, and the tooltip uses an inverted scheme the
  palette has no slot for), context-menu surfaces (row label colour depends on
  disabled/destructive state and the separator reads `MenuTokens`), and every
  hover/press/checked colour (button, checkbox, switch, slider, tabs, list/tree
  rows, toggle group, text input, dock strip/dividers), which stay on their
  `Transition` paths.
- *Next.* (1) Resting colour as a token where state colour is a *transition
  between two tokens* (button, switch): needs a state-aware token or a
  `ThemeBackgroundColor` plus a hover overlay, to be designed. (2) Give `kbd` a
  `ThemeBackgroundColor`-based standard variant and keep `KbdCustomColors` for callers.
  (3) `ThemeContext`/`SurfaceLevel` if panels need local palettes (not adopted: `surface.rs`'s `Surface`/`Emphasis` answer "does a control have a fill", a different question from Feathers' four background levels).
  (4) Only then re-evaluate BSN and port leaf widgets to `bsn!` scenes.
