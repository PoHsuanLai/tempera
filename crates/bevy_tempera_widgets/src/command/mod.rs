//! Command palette behaviour: a text input over a list of items, with a
//! highlight that follows the keyboard.
//!
//! The palette is a tree the styled layer spawns and this module animates:
//!
//! ```text
//! Command                      root, carries CommandQuery
//! ├── (input row) └── CommandInput   the text field; Role::ComboBox
//! └── CommandList              Role::ListBox
//!     ├── CommandEmpty         shown when no item is visible
//!     └── CommandGroup         hidden when none of its items is visible
//!         └── CommandItem      Role::ListBoxOption
//! ```
//!
//! ## What the palette does
//!
//! - **Emits the query.** Whenever the input text changes, the palette fires
//!   `ValueChange<String>` on its [`Command`] entity (`is_final = false`: the
//!   user is still typing) and keeps the text in [`CommandQuery`].
//! - **Highlights one item.** Bevy's `Selected` marks it. Arrow Up/Down move it
//!   over the *visible* items only (not hidden, not disabled), wrapping at the
//!   ends. When the highlighted item becomes hidden, or none is highlighted, it
//!   moves to the first visible item.
//! - **Activates.** Enter activates the highlighted item and a click activates
//!   the clicked one, firing [`CommandActivated`] on the palette.
//! - **Focuses the input** when the palette becomes visible.
//! - **Accessibility.** The input is a `ComboBox` whose `active_descendant`
//!   (and Bevy's `ActiveDescendant`) tracks the highlight; the list is a
//!   `ListBox` and each item a `ListBoxOption` with its label, `selected` and
//!   `disabled`.
//!
//! ## Matching is the app's job
//!
//! The palette ships no matcher and never hides or reorders items itself. The
//! app observes the query and marks items [`CommandHidden`] (no space, skipped
//! by Up/Down; a group with no visible item hides too). A case-insensitive
//! substring filter is one observer:
//!
//! ```ignore
//! commands.entity(palette).observe(
//!     |on: On<ValueChange<String>>,
//!      items: Query<(Entity, &CommandItem)>,
//!      mut commands: Commands| {
//!         for (item, spec) in &items {
//!             if spec.label.to_lowercase().contains(&on.value.to_lowercase()) {
//!                 commands.entity(item).remove::<CommandHidden>();
//!             } else {
//!                 commands.entity(item).insert(CommandHidden);
//!             }
//!         }
//!     },
//! );
//! ```
//!
//! Reorder the children of a [`CommandGroup`] to reorder results; navigation
//! follows tree order. [`MatchRanges`] on an item records matched characters,
//! which the styled layer emphasises.
//!
//! Nothing here has a colour or a size.

use std::ops::Range;

use accesskit::{HasPopup, Node as AccessNode, NodeId, Role};
use bevy::a11y::AccessibilityNode;
use bevy::ecs::schedule::common_conditions::any_match_filter;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use bevy::text::EditableText;
use bevy::ui::Selected;
use bevy::ui_widgets::{ActiveDescendant, ValueChange};

#[cfg(test)]
mod tests;

// ---------------------------------------------------------------------------
// Data: what the caller describes
// ---------------------------------------------------------------------------

/// Per-item input to the styled layer's `spawn_command`. Colour-free: the
/// shortcut is display segments (`["Ctrl", "K"]`); the styled layer draws them.
#[derive(Clone, Debug, Default)]
pub struct CommandItemSpec {
    /// Stable id the app dispatches on. Emitted in [`CommandActivated`].
    pub id: String,
    /// Display label .
    pub label: String,
    /// Extra words for the app's matcher (not shown, not used by the palette).
    pub keywords: Vec<String>,
    /// Shortcut display segments, drawn right-aligned.
    pub shortcut: Option<Vec<String>>,
    /// Greyed out and not activatable; skipped by Up/Down.
    pub disabled: bool,
}

impl CommandItemSpec {
    /// An item with this id, no label and no shortcut.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            ..default()
        }
    }

    /// Sets the display label.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Words, besides the label, for the app's matcher to consider.
    #[must_use]
    pub fn keywords(mut self, keywords: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.keywords = keywords.into_iter().map(Into::into).collect();
        self
    }

    /// The shortcut as display segments. The styled crate adds a `shortcut`
    /// method taking anything it can turn into a chord.
    #[must_use]
    pub fn shortcut_segments(mut self, segments: Vec<String>) -> Self {
        self.shortcut = Some(segments);
        self
    }

    /// Marks the item as not activatable.
    #[must_use]
    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }
}

/// A named group of items, with a heading.
#[derive(Clone, Debug, Default)]
pub struct CommandSection {
    /// The heading drawn above the section's items.
    pub heading: String,
    /// The section's items, in order.
    pub items: Vec<CommandItemSpec>,
}

impl CommandSection {
    /// An empty section under `heading`.
    pub fn new(heading: impl Into<String>) -> Self {
        Self {
            heading: heading.into(),
            items: Vec::new(),
        }
    }

    /// Appends one item.
    #[must_use]
    pub fn item(mut self, item: CommandItemSpec) -> Self {
        self.items.push(item);
        self
    }

    /// Appends several items.
    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = CommandItemSpec>) -> Self {
        self.items.extend(items);
        self
    }
}

// ---------------------------------------------------------------------------
// Components
// ---------------------------------------------------------------------------

/// Root of a command palette.
#[derive(Component, Debug, Default, Reflect)]
#[reflect(Component)]
#[require(CommandQuery)]
pub struct Command;

/// The palette's current query: the text of its input, as last emitted.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Component)]
pub struct CommandQuery(pub String);

/// The text field. Carries `EditableText`; becomes the palette's combobox.
#[derive(Component, Debug, Default, Reflect)]
#[reflect(Component)]
pub struct CommandInput;

/// The list of groups and items. A `ListBox` for assistive technology.
#[derive(Component, Debug, Default, Reflect)]
#[reflect(Component)]
#[require(AccessibilityNode(AccessNode::new(Role::ListBox)))]
pub struct CommandList;

/// A section: a heading and its items. Hidden when none of its items is
/// visible.
#[derive(Component, Debug, Default, Reflect)]
#[reflect(Component)]
pub struct CommandGroup;

/// The empty-state placeholder. Shown when no item is visible.
#[derive(Component, Debug, Default, Reflect)]
#[reflect(Component)]
pub struct CommandEmpty;

/// An item. `id` is what [`CommandActivated`] carries.
#[derive(Component, Clone, Debug, Default, Reflect)]
#[reflect(Component)]
#[require(AccessibilityNode(AccessNode::new(Role::ListBoxOption)))]
pub struct CommandItem {
    /// Stable id, as in [`CommandItemSpec::id`].
    pub id: String,
    /// Display label.
    pub label: String,
    /// Words for the app's matcher.
    pub keywords: Vec<String>,
    /// Greyed out and skipped by Up/Down.
    pub disabled: bool,
}

impl CommandItem {
    /// The item for a spec.
    pub fn from_spec(spec: &CommandItemSpec) -> Self {
        Self {
            id: spec.id.clone(),
            label: spec.label.clone(),
            keywords: spec.keywords.clone(),
            disabled: spec.disabled,
        }
    }
}

/// Put on an item by the app to hide it. Hidden items are not displayed, not
/// highlighted and skipped by Up/Down. The palette never adds or removes this
/// itself.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Component)]
pub struct CommandHidden;

/// Which characters of an item's label matched the query, as byte ranges into
/// [`CommandItem::label`]. Set by the app's matcher; the styled layer emphasises
/// them. Ranges may be in any order and may overlap; ones that are out of
/// bounds or not on character boundaries are ignored.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Component)]
pub struct MatchRanges(pub Vec<Range<usize>>);

impl MatchRanges {
    /// Split `label` into `(text, matched)` pieces in order. Invalid ranges
    /// are dropped, overlapping and touching ones merged. The pieces always
    /// concatenate to `label`.
    pub fn segments<'a>(&self, label: &'a str) -> Vec<(&'a str, bool)> {
        let mut ranges: Vec<Range<usize>> = self
            .0
            .iter()
            .filter(|r| {
                r.start < r.end
                    && r.end <= label.len()
                    && label.is_char_boundary(r.start)
                    && label.is_char_boundary(r.end)
            })
            .cloned()
            .collect();
        ranges.sort_by_key(|r| r.start);
        let mut merged: Vec<Range<usize>> = Vec::new();
        for r in ranges {
            match merged.last_mut() {
                Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
                _ => merged.push(r),
            }
        }
        let mut out = Vec::new();
        let mut at = 0;
        for r in merged {
            if r.start > at {
                out.push((&label[at..r.start], false));
            }
            out.push((&label[r.clone()], true));
            at = r.end;
        }
        if at < label.len() {
            out.push((&label[at..], false));
        }
        out
    }
}

/// Fired on the [`Command`] root when the user activates an item (Enter, or a
/// click):
///
/// ```ignore
/// commands.entity(palette).observe(|on: On<CommandActivated>| {
///     info!("activated: {}", on.id);
/// });
/// ```
#[derive(EntityEvent, Clone, Debug, Reflect)]
#[reflect(Event)]
pub struct CommandActivated {
    /// The palette root the item belongs to.
    #[event_target]
    pub palette: Entity,
    /// The id of the activated item.
    pub id: String,
}

// ---------------------------------------------------------------------------
// Plugin
// ---------------------------------------------------------------------------

/// The command palette's per-frame systems, in the order they run. A host can
/// order its own matching `.after(CommandSystems::Query)` and
/// `.before(CommandSystems::Visibility)`: the app reads the proposed query,
/// toggles [`CommandHidden`] / [`MatchRanges`], and the behaviour then applies
/// them to layout and the highlight.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommandSystems {
    /// Reads each palette's input and proposes the query (`ValueChange<String>`).
    Query,
    /// Applies [`CommandHidden`] to layout and keeps one item highlighted.
    Visibility,
    /// Moves keyboard focus into a palette that was shown.
    Focus,
}

/// Something that changes what is visible or navigable in a palette happened:
/// an item or group appeared, was hidden or shown, was disabled, was
/// highlighted or lost the highlight, or went away. `Changed<T>` cannot see a
/// removal, so those are read from `RemovedComponents`.
fn palette_content_changed(
    touched: Query<
        (),
        Or<(
            Added<CommandItem>,
            Changed<CommandItem>,
            Added<CommandGroup>,
            Added<CommandEmpty>,
            Added<CommandHidden>,
            Added<Selected>,
        )>,
    >,
    mut hidden: RemovedComponents<CommandHidden>,
    mut selected: RemovedComponents<Selected>,
    mut items: RemovedComponents<CommandItem>,
) -> bool {
    let removed = hidden.read().count() + selected.read().count() + items.read().count();
    removed > 0 || !touched.is_empty()
}

/// Registers the command palette's behaviour. Takes nothing from the host but
/// input focus and picking. Its systems run in [`CommandSystems`], each behind a
/// change-based run condition, so an idle palette costs nothing per frame.
pub struct CommandBehaviorPlugin;

impl Plugin for CommandBehaviorPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Command>();
        app.register_type::<CommandQuery>();
        app.register_type::<CommandInput>();
        app.register_type::<CommandList>();
        app.register_type::<CommandGroup>();
        app.register_type::<CommandEmpty>();
        app.register_type::<CommandItem>();
        app.register_type::<CommandHidden>();
        app.register_type::<MatchRanges>();
        app.register_type::<CommandActivated>();
        app.add_observer(on_input_added)
            .add_observer(on_item_added)
            .add_observer(on_highlight_added)
            .add_observer(on_highlight_removed)
            .add_observer(on_item_click)
            .add_observer(on_keyboard)
            .configure_sets(
                Update,
                (
                    CommandSystems::Query,
                    CommandSystems::Visibility,
                    CommandSystems::Focus,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    emit_query
                        .run_if(any_match_filter::<(With<CommandInput>, Changed<EditableText>)>)
                        .in_set(CommandSystems::Query),
                    (sync_display, sync_highlight)
                        .run_if(palette_content_changed)
                        .in_set(CommandSystems::Visibility),
                    focus_input_on_show
                        .run_if(any_match_filter::<(With<Command>, Changed<InheritedVisibility>)>)
                        .in_set(CommandSystems::Focus),
                ),
            );
    }
}

// ---------------------------------------------------------------------------
// Accessibility
// ---------------------------------------------------------------------------

fn combobox_node() -> AccessNode {
    let mut node = AccessNode::new(Role::ComboBox);
    node.set_has_popup(HasPopup::Listbox);
    node.set_expanded(true);
    node
}

/// The text field is the combobox. `TextInput` gave it `Role::TextInput`; it
/// keeps its value and the rest, so the role is changed in place.
fn on_input_added(
    on: On<Add<CommandInput>>,
    mut nodes: Query<&mut AccessibilityNode>,
    mut commands: Commands,
) {
    if let Ok(mut node) = nodes.get_mut(on.entity) {
        node.0.set_role(Role::ComboBox);
        node.0.set_has_popup(HasPopup::Listbox);
        node.0.set_expanded(true);
    } else {
        commands
            .entity(on.entity)
            .insert(AccessibilityNode(combobox_node()));
    }
    commands.entity(on.entity).insert(ActiveDescendant(None));
}

fn on_item_added(
    on: On<Add<CommandItem>>,
    mut items: Query<(&CommandItem, &mut AccessibilityNode)>,
) {
    if let Ok((item, mut node)) = items.get_mut(on.entity) {
        node.0.set_label(item.label.as_str());
        if item.disabled {
            node.0.set_disabled();
        }
    }
}

/// The palette an entity is in, if any.
fn palette_of(
    entity: Entity,
    parents: &Query<&ChildOf>,
    palettes: &Query<(), With<Command>>,
) -> Option<Entity> {
    parents
        .iter_ancestors(entity)
        .find(|e| palettes.contains(*e))
}

fn on_highlight_added(
    on: On<Add<Selected>>,
    items: Query<(), With<CommandItem>>,
    parents: Query<&ChildOf>,
    palettes: Query<(), With<Command>>,
    children: Query<&Children>,
    inputs: Query<(), With<CommandInput>>,
    mut nodes: Query<&mut AccessibilityNode>,
    mut commands: Commands,
) {
    if !items.contains(on.entity) {
        return;
    }
    if let Ok(mut node) = nodes.get_mut(on.entity) {
        node.0.set_selected(true);
    }
    let Some(palette) = palette_of(on.entity, &parents, &palettes) else {
        return;
    };
    for input in children
        .iter_descendants(palette)
        .filter(|e| inputs.contains(*e))
    {
        if let Ok(mut node) = nodes.get_mut(input) {
            node.0.set_active_descendant(NodeId(on.entity.to_bits()));
        }
        commands
            .entity(input)
            .insert(ActiveDescendant(Some(on.entity)));
    }
}

fn on_highlight_removed(
    on: On<Remove<Selected>>,
    items: Query<(), With<CommandItem>>,
    parents: Query<&ChildOf>,
    palettes: Query<(), With<Command>>,
    children: Query<&Children>,
    inputs: Query<&ActiveDescendant, With<CommandInput>>,
    mut nodes: Query<&mut AccessibilityNode>,
    mut commands: Commands,
) {
    if !items.contains(on.entity) {
        return;
    }
    if let Ok(mut node) = nodes.get_mut(on.entity) {
        node.0.set_selected(false);
    }
    let Some(palette) = palette_of(on.entity, &parents, &palettes) else {
        return;
    };
    for input in children.iter_descendants(palette) {
        // Only if the combobox still points here: a move to another item
        // sets the new one first.
        if inputs.get(input).is_ok_and(|a| a.0 == Some(on.entity)) {
            if let Ok(mut node) = nodes.get_mut(input) {
                node.0.clear_active_descendant();
            }
            commands.entity(input).insert(ActiveDescendant(None));
        }
    }
}

// ---------------------------------------------------------------------------
// The query
// ---------------------------------------------------------------------------

/// Whenever a palette's input text differs from its [`CommandQuery`], store it
/// and propose it: `ValueChange<String>` on the palette.
fn emit_query(
    inputs: Query<(Entity, &EditableText), (With<CommandInput>, Changed<EditableText>)>,
    parents: Query<&ChildOf>,
    palettes: Query<(), With<Command>>,
    mut queries: Query<&mut CommandQuery>,
    mut commands: Commands,
) {
    for (input, text) in &inputs {
        let Some(palette) = palette_of(input, &parents, &palettes) else {
            continue;
        };
        let Ok(mut query) = queries.get_mut(palette) else {
            continue;
        };
        let value = text.value().to_string();
        if query.0 == value {
            continue;
        }
        query.0 = value.clone();
        commands.trigger(ValueChange {
            source: palette,
            value,
            is_final: false,
        });
    }
}

// ---------------------------------------------------------------------------
// Visibility
// ---------------------------------------------------------------------------

fn display(visible: bool) -> Display {
    if visible {
        Display::Flex
    } else {
        Display::None
    }
}

/// Apply [`CommandHidden`] to layout, and hide the groups and show the
/// placeholder that follow from it. Derived state: nothing here looks at the
/// query.
fn sync_display(
    palettes: Query<Entity, With<Command>>,
    children: Query<&Children>,
    hidden: Query<Has<CommandHidden>, With<CommandItem>>,
    mut item_nodes: Query<(&mut Node, Has<CommandHidden>), With<CommandItem>>,
    mut group_nodes: Query<(&mut Node, &Children), (With<CommandGroup>, Without<CommandItem>)>,
    mut empty_nodes: Query<
        &mut Node,
        (
            With<CommandEmpty>,
            Without<CommandItem>,
            Without<CommandGroup>,
        ),
    >,
) {
    for (mut node, is_hidden) in &mut item_nodes {
        let want = display(!is_hidden);
        if node.display != want {
            node.display = want;
        }
    }
    for (mut node, kids) in &mut group_nodes {
        let any = kids.iter().any(|k| hidden.get(k) == Ok(false));
        let want = display(any);
        if node.display != want {
            node.display = want;
        }
    }
    for palette in &palettes {
        let any = children
            .iter_descendants(palette)
            .any(|e| hidden.get(e) == Ok(false));
        for e in children.iter_descendants(palette) {
            if let Ok(mut node) = empty_nodes.get_mut(e) {
                let want = display(!any);
                if node.display != want {
                    node.display = want;
                }
            }
        }
    }
}

/// The items Up/Down can land on, in tree order: not hidden, not disabled.
fn navigable(
    palette: Entity,
    children: &Query<&Children>,
    items: &Query<(&CommandItem, Has<CommandHidden>)>,
) -> Vec<Entity> {
    children
        .iter_descendants(palette)
        .filter(|e| {
            items
                .get(*e)
                .is_ok_and(|(item, hidden)| !hidden && !item.disabled)
        })
        .collect()
}

/// Keep exactly one navigable item highlighted: if the highlighted one is
/// gone from the visible set (or nothing is highlighted), the first visible
/// item takes it.
fn sync_highlight(
    palettes: Query<Entity, With<Command>>,
    children: Query<&Children>,
    items: Query<(&CommandItem, Has<CommandHidden>)>,
    highlighted: Query<(), With<Selected>>,
    mut commands: Commands,
) {
    for palette in &palettes {
        let nav = navigable(palette, &children, &items);
        let marked: Vec<Entity> = children
            .iter_descendants(palette)
            .filter(|e| items.contains(*e) && highlighted.contains(*e))
            .collect();
        if marked.len() == 1 && nav.contains(&marked[0]) {
            continue;
        }
        let keep = marked
            .iter()
            .copied()
            .find(|e| nav.contains(e))
            .or_else(|| nav.first().copied());
        for e in marked {
            if Some(e) != keep {
                commands.entity(e).remove::<Selected>();
            }
        }
        if let Some(e) = keep {
            commands.entity(e).insert(Selected);
        }
    }
}

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

fn on_item_click(
    on: On<PointerClick>,
    items: Query<&CommandItem>,
    parents: Query<&ChildOf>,
    palettes: Query<(), With<Command>>,
    mut commands: Commands,
) {
    let Ok(item) = items.get(on.entity) else {
        return;
    };
    if item.disabled {
        return;
    }
    if let Some(palette) = palette_of(on.entity, &parents, &palettes) {
        commands.trigger(CommandActivated {
            palette,
            id: item.id.clone(),
        });
    }
}

/// Up/Down move the highlight over visible items, Enter activates it. The
/// focus stays in the text input and this acts *there*, at the hop where the
/// event reaches the [`CommandInput`], then looks up the palette.
///
/// It cannot wait for the palette root: Bevy's `TextInput` consumes
/// ArrowUp/ArrowDown (it moves its own caret, which on a single line just jumps
/// to the start or end and is harmless) and stops the event, so the root never
/// sees them. Enter is not consumed and keeps bubbling, which is why this acts
/// at the input only and not again at the root.
fn on_keyboard(
    on: On<FocusedInput<KeyboardInput>>,
    inputs: Query<(), With<CommandInput>>,
    parents: Query<&ChildOf>,
    palettes: Query<(), With<Command>>,
    children: Query<&Children>,
    items: Query<(&CommandItem, Has<CommandHidden>)>,
    highlighted: Query<(), With<Selected>>,
    mut commands: Commands,
) {
    let input = &on.event().input;
    if !input.state.is_pressed() || !inputs.contains(on.focused_entity) {
        return;
    }
    let Some(palette) = palette_of(on.focused_entity, &parents, &palettes) else {
        return;
    };
    let nav = navigable(palette, &children, &items);
    if nav.is_empty() {
        return;
    }
    let current = nav.iter().position(|e| highlighted.contains(*e));
    let step = |delta: i32| -> Entity {
        let n = nav.len() as i32;
        let next = match current {
            Some(i) => (i as i32 + delta).rem_euclid(n),
            None if delta > 0 => 0,
            None => n - 1,
        };
        nav[next as usize]
    };
    match input.key_code {
        KeyCode::ArrowDown | KeyCode::ArrowUp => {
            let target = step(if input.key_code == KeyCode::ArrowDown {
                1
            } else {
                -1
            });
            for e in children.iter_descendants(palette) {
                if e != target && highlighted.contains(e) {
                    commands.entity(e).remove::<Selected>();
                }
            }
            commands.entity(target).insert(Selected);
        }
        KeyCode::Enter if !input.repeat => {
            let target = current.map_or(nav[0], |i| nav[i]);
            if let Ok((item, _)) = items.get(target) {
                commands.trigger(CommandActivated {
                    palette,
                    id: item.id.clone(),
                });
            }
        }
        _ => {}
    }
}

/// Give the palette's search input keyboard focus whenever the palette is
/// (or becomes) visible.
///
/// Covers both a palette spawned visible and one spawned hidden then shown.
/// Bevy's `AutoFocus` would fire at spawn regardless of visibility, so a
/// hidden palette would grab focus before anyone opened it.
fn focus_input_on_show(
    palettes: Query<(Entity, &InheritedVisibility), (With<Command>, Changed<InheritedVisibility>)>,
    children: Query<&Children>,
    inputs: Query<(), With<CommandInput>>,
    focus: Option<ResMut<InputFocus>>,
) {
    let Some(mut focus) = focus else {
        return;
    };
    for (palette, visible) in &palettes {
        if !visible.get() {
            continue;
        }
        if let Some(input) = children
            .iter_descendants(palette)
            .find(|e| inputs.contains(*e))
        {
            focus.set(input, FocusCause::Navigated);
        }
    }
}
