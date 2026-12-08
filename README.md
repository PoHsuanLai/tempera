# bevy_tempera

Theme-aware widgets for `bevy_ui`, and the application shell built out of them.

## Install

```sh
cargo add bevy_tempera
# optional integrations: the dock's chrome and the keybind/command widgets
cargo add bevy_tempera --features dock,input
```

Compatibility:

| bevy | bevy_tempera |
| --- | --- |
| 0.20 | 0.1 |

The crates were renamed from `tempera*` to `bevy_tempera*` before their first
publication; see the [changelog](https://github.com/PoHsuanLai/tempera/blob/main/CHANGELOG.md).

## Crates

Layers, one workspace (see [the design](https://github.com/PoHsuanLai/tempera/blob/main/docs/design/002-bevy-native-architecture.md)):

| crate | what it owns |
| --- | --- |
| `bevy_tempera_theme` | design tokens: spacing scale, palette, type ramp |
| `bevy_tempera_widgets` | the unstyled behaviour layer (like `bevy_ui_widgets`): state, input, events, accessibility — no colours or sizes |
| `bevy_tempera` | the styled widgets (like `bevy_feathers`): buttons, dialogs, menus, selects, sliders, rows — the drawing |
| `bevy_tempera_input` | keybinds, commands, conditions, and dispatch — no UI, no dependency on `bevy_tempera` |
| `bevy_tempera_dock` | panes, splits, dividers, resize, and layout persistence — no colours, no dependency on the theme |
| `bevy_tempera_tree` | hierarchy, expansion, filtering, and indent — for any tree view |
| `bevy_tempera_settings` | a tabbed settings dialog — the chrome, not what goes in it |

The styled crate's package and library are both `bevy_tempera`, so a use site reads
`bevy_tempera::button`. `bevy_tempera_widgets` (lib `bevy_tempera_widgets`) holds behaviour
only and depends on neither `bevy_tempera_theme` nor `bevy_tempera`; a test enforces it,
and the same test keeps `bevy_tempera_input` and `bevy_tempera_dock` off both, with every
feature on.

### Features of `bevy_tempera`

| feature | adds |
| --- | --- |
| `input` | `bevy_tempera::input`: command-backed tooltip shortcuts (`TooltipShortcutFor`), menu registries (`menu_item`, `VisibleWhen`, `MenuShortcutFor`), `From<Chord> for KbdChord`. Depends on `bevy_tempera_input`. Replaces `bevy_tempera_input/widgets`. |
| `dock` | `bevy_tempera::dock`: divider hover tint, page-strip chip colours, section-card padding and row sizing. Depends on `bevy_tempera_dock`. |

With a feature on, `TemperaPlugins` includes its plugin
(`input::TemperaInputWidgetsPlugin`, `dock::TemperaDockStylePlugin`); the
host still adds `TemperaInputPlugin` / `TemperaDockPlugin` itself.

## Setup

bevy_tempera never adds a Bevy plugin on your behalf. Add Bevy's, the three
host-owned ones, then `TemperaPlugins`:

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

`DefaultPlugins` supplies Bevy's headless widgets, input focus and dispatch (or
add `UiWidgetsPlugins` + `InputFocusPlugin` + `InputDispatchPlugin`). `SvgPlugin`
is asserted, because icons are blank without it; `TabNavigationPlugin` (Tab
moves focus) and `CursorIconPlugin` (cursor changes) are not, since nothing
breaks without them. If a prerequisite is missing, `TemperaPlugins` panics at
startup and names it. `TemperaSettingsPlugin` additionally needs
`ScrollAreaPlugin`, which `DefaultPlugins` has.

**Arrow-key focus navigation is opt-in.** Bevy 0.20's directional navigation is a
framework with no key binding, and `DefaultPlugins` does not add it. To get it
add `DirectionalNavigationPlugin` and `bevy_tempera::directional::ArrowKeyNavigationPlugin`;
entities carrying `AutoDirectionalNavigation` (the settings sidebar entries and
the dock's page-strip chips already do) then move focus with the arrow keys. See the
[changelog](https://github.com/PoHsuanLai/tempera/blob/main/CHANGELOG.md) for migrating.

## The line the layers hold

A widget knows how to draw itself and nothing about who asked. A shell crate
knows what an application *shape* is — that panes divide, that commands have
conditions, that a tree collapses — and still nothing about any particular
application.

**Neither may name a specific app.** The shell crates were extracted from a host application, where that rule was
enforced by a cargo workspace `exclude`: a shell crate could not depend on the
application's packages because they were not members. Living in a separate
repository is the stronger form of the same rule — there is no lint to configure and no
convention to remember, because the dependency cannot resolve.

The practical test:

```sh
cargo test --workspace --all-features
```

This must pass with no application checked out at all.

## Design notes

A few decisions shape everything here and are worth stating up front.

### bevy_tempera_input

**Commands are entities.** The components tempera interprets are `CommandId`,
`CommandLabel`, `Keybind`, `OnPress`, and the optional `OnRelease` / `When` /
`Priority`. An application attaches its own components to the same entity for
anything tempera has no business modelling — a palette grouping, an icon, an
owning extension id — and queries them itself. Optional behaviour is an *absent
component*, never an `Option` field, which is why adding conditions to the model
did not grow the registration call another positional argument.

**Conditions, not focus scopes.** The obvious design — the focused widget owns a
scope, and scopes shadow each other — cannot express the cases that matter. In
VS Code, `Escape` closes the completion popup, else collapses the multi-cursor,
else closes the find bar, else leaves the terminal: four handlers reachable from
one focused widget, separated by *application state*. A `When` condition is an
ordinary Bevy run condition, so `.and()` / `not()` compose for free and the app
writes typed systems instead of strings in a bespoke expression language.

That choice is also forced by the ecosystem. leafwing reads
`ButtonInput<KeyCode>` — a global state resource — while Bevy's focus bubbling
dispatches a stream of events; by the time leafwing sees a key, the routing
information focus would filter on is gone, and chords inherently need state
rather than edges. Bevy's own discussion of this
([bevyengine/bevy#15374](https://github.com/bevyengine/bevy/discussions/15374))
has been open since 2024 with no shipped answer.

### bevy_tempera_dock

**The tree is declared, not spawned.** `DockLayout` is plain serializable data
with no `Entity` in it, so one type serves three jobs that would otherwise drift
apart: a host declares a layout, a saved layout deserializes into it, and a
runtime rearrangement edits it in place. The build then *reconciles* by `PaneId`
rather than re-spawning — a pane that survives a layout change keeps its entity,
and with it whatever content another crate parented in. Rebuilding the world on
every resize would work exactly once.

**Content finds its pane; the dock never pushes.** A panel queries for its pane
by string id and parents itself in. That inversion is what lets a panel live in a
crate the dock has never heard of, and it is why an unrecognised id is
*ignorable* rather than wrong — the same doctrine `bevy_tempera_input` applies to a
saved keybind naming a command that no longer exists.

**No floating panes.** Overlays are real, but they need z-order, viewport
clamping and their own drag behaviour, none of which is a split; modelling them
in the tree would mean two layout modes forever. A pane frame is `relative` +
`clip` instead, so a host anchors absolutely-positioned chrome to whichever pane
it likes. This is also what keeps resize *positional* — a divider finds its
neighbours by index among its parent's children, never by marker — which is what
makes a future drag-to-rearrange nearly free.

**Several contents in one pane are not a node kind.** A pane can hold N pages
with one showing — what a tab bar, a mode switcher and a stacked view all reduce
to — but there is no `DockTree::Tabs` variant and there will not be one. The
tree answers exactly one question, *how does the window divide*, and switching
page divides nothing: no divider moves, nothing resizes, the split structure is
identical either side. So pages are components on a pane's children, the tree is
untouched, and the layout format does not move.

`ActivePage` lives on the pane rather than in a resource, so two panes holding
pages are independent — and the crate draws no chooser. `PageLabel`, `PageIcon`
and `PageOrder` exist so whatever *does* draw one has the metadata, whether that
is a tab strip, a sidebar of icons, or a keybind with no UI at all. Same split
GTK makes between `Stack` and `StackSwitcher`.

This replaced an earlier `center_mode` module that hardcoded both "the swappable
surface is the center one" and "there is exactly one of them". Neither is a
property of a shell.

Drag-to-rearrange is not built, and that one *is* a tree change. The shape is
paid for: resize is positional, so reordering a split's children needs no
divider bookkeeping; a pane frame is a distinct entity from its content, so a
move is one reparent with the content following; and `DockCommands::move_pane`
is already the tree surgery a drop would call.

### bevy_tempera_tree

**It computes a flat list; it spawns nothing.** `visible_rows` is a pure function
returning rows in render order — no `World`, no `Commands`, no entity created.
That is how real tree views work: VS Code's explorer, Chrome DevTools' DOM tree
and every file manager keep a flat visible array and splice collapsed subtrees
*out* of it, rather than keeping a container element per group and hiding it. A
collapsed folder should cost nothing, not one UI node per file inside it. The
trade is stated plainly in the module docs — toggling a group re-emits the list,
so rows respawn where a container model would have flipped a flag.

**Items are discovered, not declared** — the opposite of `bevy_tempera_dock`, and for
a concrete reason. A dock layout *is* authored: a human writes ten panes and it
round-trips to disk. A browser tree is minted by a filesystem walk and extended
by plugin scans that finish after the window is up. So hierarchy is read off
components a host's scanner writes, and only *expansion* persists. The cost is
paid honestly: unlike `DockLayout::validate`, a duplicate group id or a parent
cycle is detectable only while walking, so the offending row is warned about and
dropped rather than caught early.

**Expansion is stored as deviations from the declared default**, in two sets and
not one. A single set of open ids carries one bit per group where the question
needs two — *is it open*, and *did the user say so*. Without the second, a
default-open group is inexpressible, which is exactly why the browser this
replaced grew a second state mechanism with the opposite default and hand-written
match arms per section. Here a section is just a root group.

Keyboard navigation is genuinely missing, not refused.

### bevy_tempera_settings

**Tabs are declared, not enumerated.** The dialog this replaced had a closed
six-variant enum, and adding a tab meant editing four places that had to stay in
lockstep — the enum, a label table, a `SystemParam` with six named queries, and
two hand-written six-tuples. Miss one and tab switching broke silently for
*every* tab, because the six-way destructure bailed. It also could not work
here: a crate that names `Audio` and `Extensions` knows it is running a DAW. A
tab is now an entity, ordered by `TabOrder`, which means an **extension** can
contribute one — something the enum made impossible.

**Content finds its body; the dialog never pushes.** Same inversion as the dock:
a panel queries by string id and parents itself in, so a tab's content can live
in a crate this one has never heard of.

**The sidebar is a Bevy `TabList`.** Entries are `Tab`s, the selection is Bevy's
`SelectedTab`, and keys, clicks, roving focus and accessibility are Bevy's.
Because a settings dialog is an app-shell composition that should work out of the
box, the plugin attaches `tablist_self_update` to its *own* sidebar entity (not
globally, which would stamp every `TabList`); set `SettingsSelfUpdate(false)` to
only receive proposals. `SettingsTabs` reads and sets the selection by `TabId`.

**It owns the chrome and nothing else.** Not the preference values (a control's
write-back names a host type, so the binding is the host's), not persistence
(there is nothing to persist but the selected tab), not the form rows
(`bevy_tempera::setting_row` and `bevy_tempera::list_row`), and not opening the dialog —
`SettingsOpen` is mirrored onto `Visibility` and never set here. Closing is
*reported* rather than swallowed, preserving tempera's deliberately
source-of-truth-agnostic `DialogDismissed`.

The title-bar height is the detail worth noting: the old code carried
`const TITLE_BAR_HEIGHT = 44.0`, a hand-copy of a tempera internal that nothing
kept in step, and subtracted it to size the content row. Here the row is
`flex_grow: 1.0`, so the number never has to be known.
