#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
//! Tempera — theme-aware UI widgets for `bevy_ui`.
//!
//! Each widget is its own Bevy plugin. Add the widget plugins you want,
//! or use [`TemperaPlugins`] to add them all.
//!
//! ## Theme tokens
//!
//! Colours are [`ColorPalette`] slots published into `bevy_feathers`' `UiTheme`
//! under string tokens (see [`theme::tokens`]), and nodes paint from them with
//! Feathers' `ThemeBackgroundColor`, `ThemeBorderColor` and `ThemeTextColor`.
//! Feathers' own systems do the repainting, so tempera needs Feathers'
//! `FeathersCorePlugin` (part of `FeathersPlugins`): [`TemperaPlugins`] asserts
//! it. Change [`ColorPalette`] and Feathers widgets and tempera widgets both
//! follow.
//!
//! The rest of the theme data is decomposed into small, independent resources
//! ([`ColorPalette`], [`Spacing`], [`Typography`], [`FontHandle`],
//! [`menu_tokens::MenuTokens`]). Widget systems pull only the sub-resources they
//! actually read, which keeps scheduling parallel and dependencies
//! visible.
//!
//! ```ignore
//! use bevy::prelude::*;
//! use bevy_feathers::FeathersPlugins;
//! use bevy_resvg::plugin::SvgPlugin;
//! use bevy_tempera::TemperaPlugins;
//!
//! App::new()
//!     .add_plugins((DefaultPlugins, FeathersPlugins, SvgPlugin))
//!     .add_plugins(TemperaPlugins)
//!     .run();
//! ```
//!
//! ## Features
//!
//! - `dock`: dock chrome in [`dock`], and the dock itself as `dock_core`
//!   (`bevy_tempera_dock`).
//! - `input`: command-backed shortcuts and menu registries in [`input`], and the
//!   command/chord crate as `input_core` (`bevy_tempera_input`).
//!
//! With a feature on, depend on `bevy_tempera` alone: the unstyled crate is
//! re-exported next to the styled module that dresses it, so
//! `bevy_tempera::dock_core::TemperaDockPlugin` and
//! `bevy_tempera::input_core::chord::key` need no second dependency line.
//!
//! ## Widgets propose, the app decides
//!
//! A widget reports what the user did (`ValueChange<T>`) and does not apply
//! it. Either handle the event yourself, or add [`TemperaSelfUpdatePlugin`]
//! (not in [`TemperaPlugins`]) to have every widget update its own state; see
//! the [`self_update`] module.
//!
//! tempera never adds a Bevy plugin for you. [`TemperaPlugins`] asserts the
//! prerequisites at startup and names what is missing; see
//! [`TemperaCorePlugin`].

use bevy::app::{PluginGroup, PluginGroupBuilder};
use bevy::prelude::*;

pub mod anim;

#[cfg(test)]
mod test_support;

/// Design tokens — re-exported from the [`bevy_tempera_theme`] crate.
///
/// The tokens live in their own crate because they do not depend on any
/// widget: a dock or a tree that only needs a `ColorPalette` can depend on
/// `bevy_tempera_theme` alone rather than compiling this library to get one.
/// This alias keeps every existing `bevy_tempera::theme::*` path working.
pub use bevy_tempera_theme as theme;

/// Opt-in arrow-key directional navigation, from `bevy_tempera_widgets`. Not added
/// by [`TemperaPlugins`]: key bindings are the host's. See the module docs.
pub use bevy_tempera_widgets::directional;

/// The unstyled dock (layout tree, resize, persistence), re-exported from
/// `bevy_tempera_dock` under the `dock` feature so `bevy_tempera` is the only
/// dependency a host needs. The styled chrome for it is the [`dock`] module.
///
/// A sibling of `dock` rather than nested in it: `dock` is the styled layer
/// (as `bevy_feathers` is to `bevy_ui_widgets`), and the `_core` suffix keeps
/// the two from sharing a path.
#[cfg(feature = "dock")]
#[cfg_attr(docsrs, doc(cfg(feature = "dock")))]
pub use bevy_tempera_dock as dock_core;

/// Keybinds and commands (chords, `When`, rebinding), re-exported from
/// `bevy_tempera_input` under the `input` feature. The styled integration
/// (command-backed tooltips and menu registries) is the [`input`] module.
#[cfg(feature = "input")]
#[cfg_attr(docsrs, doc(cfg(feature = "input")))]
pub use bevy_tempera_input as input_core;

pub mod menu_tokens;

pub mod button;
pub mod card;
pub mod checkbox;
pub mod command;
pub mod context_menu;
pub mod cursor;
pub mod dialog;
#[cfg(feature = "dock")]
#[cfg_attr(docsrs, doc(cfg(feature = "dock")))]
pub mod dock;
pub mod dropdown_menu;
#[cfg(feature = "input")]
#[cfg_attr(docsrs, doc(cfg(feature = "input")))]
pub mod input;
pub mod kbd;
pub mod list_row;
pub mod number_field;
pub mod progress;
pub mod select;
pub mod self_update;
pub mod separator;
pub mod setting_row;
pub mod slider;
pub mod switch;
pub mod tabs;
pub mod text_input;
pub mod toast;
pub mod toggle_group;
pub mod tooltip;
pub mod tree_row;

pub use self_update::TemperaSelfUpdatePlugin;
pub use theme::{
    Base, ColorPalette, ControlHeight, ControlSize, Density, FontHandle, Gap, Incoherent, Metrics,
    Radius, Scale, Sizing, Spacing, Step, TemperaThemePlugin, TextScale, TextSize, ThemeConfig,
    Tokens, Typography,
};

/// The common imports: every widget's plugin, style and spawn helper.
pub mod prelude {
    pub use crate::anim::{
        Animatable, Easing, ReducedMotion, Transition, TransitionPlugin, TransitionSystems,
    };
    pub use crate::button::{
        Activate, Button, ButtonContent, ButtonSize, ButtonStyle, ButtonStylePlugin, ButtonVariant,
        IconTint, Selected, TemperaButton, spawn_button, spawn_button_sized,
    };
    pub use crate::card::{
        Card, CardBody, CardChevron, CardHeader, CardParts, CardStyle, CardStylePlugin, CardTokens,
        spawn_card,
    };
    pub use crate::checkbox::{
        CheckGlyph, Checkbox, CheckboxStyle, CheckboxStylePlugin, Checked, TemperaCheckbox,
        spawn_checkbox,
    };
    pub use crate::command::{
        Command, CommandActivated, CommandEmpty, CommandGroup, CommandGroupHeading, CommandHidden,
        CommandInput, CommandInputRow, CommandItem, CommandItemLabel, CommandItemSpec,
        CommandItemSpecExt, CommandList, CommandMatchSpan, CommandQuery, CommandSection,
        CommandSpec, CommandStyle, CommandStylePlugin, CommandSystems, MatchRanges, spawn_command,
        spawn_command_with,
    };
    pub use crate::context_menu::{
        ContextMenuStylePlugin, MenuItemShortcutExt, MenuItemSpec, MenuRequest, OpenContextMenu,
    };
    pub use crate::cursor::{
        CursorIconPlugin, DefaultCursor, EntityCursor, OverrideCursor, SystemCursorIcon,
    };
    pub use crate::dialog::{
        DEFAULT_DIALOG_Z, Dialog, DialogBackdrop, DialogCard, DialogClose, DialogConfig,
        DialogContent, DialogDismissed, DialogParts, DialogStyle, DialogStylePlugin, ModalDialog,
        ModalDialogBarrier, RequestClose, spawn_dialog,
    };
    pub use crate::dropdown_menu::{
        Dropdown, DropdownItems, DropdownMenuStylePlugin, DropdownStyle, spawn_dropdown,
    };
    pub use crate::kbd::{
        KbdColors, KbdSpec, KbdStyle, KbdStylePlugin, Repaint, spawn_kbd, spawn_kbd_with,
    };
    pub use crate::list_row::{
        ListRow, ListRowBadge, ListRowId, ListRowLead, ListRowMeta, ListRowParts, ListRowSpec,
        ListRowStyle, ListRowStylePlugin, ListRowSubtitle, ListRowTitle, ListRowTokens,
        ListRowTrail, spawn_list_row,
    };
    pub use crate::menu_tokens::{MenuStyle, MenuTokens};
    pub use crate::number_field::{
        NumberField, NumberFieldKind, NumberFieldRange, NumberFieldStep, NumberFieldStyle,
        NumberFieldStylePlugin, NumberFieldValue, spawn_number_field,
    };
    pub use crate::progress::{
        Progress, ProgressFill, ProgressStyle, ProgressStylePlugin, ProgressValue, spawn_progress,
    };
    pub use crate::select::{
        Select, SelectOption, SelectOptions, SelectStyle, SelectStylePlugin, SelectValue,
        spawn_select,
    };
    pub use crate::separator::{SeparatorAxis, SeparatorStylePlugin, spawn_separator};
    pub use crate::setting_row::{
        SettingRow, SettingRowControl, SettingRowDescription, SettingRowLabel, SettingRowSpec,
        SettingRowStyle, SettingRowStylePlugin, SettingRowTokens, SettingSection,
        spawn_section_header, spawn_setting_row,
    };
    pub use crate::slider::{
        Slider, SliderRange, SliderSize, SliderStep, SliderStyle, SliderStylePlugin, SliderThumb,
        SliderValue, ValueChange, spawn_slider,
    };
    pub use crate::switch::{
        Switch, SwitchSize, SwitchStyle, SwitchStylePlugin, SwitchThumb, spawn_switch,
    };
    pub use crate::tabs::{
        SelectedTab, Tab, TabIndicator, TabList, Tabs, TabsStyle, TabsStylePlugin, spawn_tabs,
    };
    pub use crate::text_input::{
        BevyTextInput, EditableText, EditableTextFilter, TextCursorStyle, TextEdit, TextInput,
        TextInputHandle, TextInputPlaceholder, TextInputSpec, TextInputStyle, TextInputStylePlugin,
        TextInputVariant, TextReadWriteMode, TextSubmitted, spawn_text_input,
        spawn_text_input_with,
    };
    pub use crate::theme::{ColorPalette, FontHandle, Spacing, TemperaThemePlugin, Typography};
    pub use crate::toast::{
        ProgressToast, Toast, ToastConfig, ToastDismissReason, ToastDismissed, ToastDismissible,
        ToastDuration, ToastExpired, ToastMessage, ToastPosition, ToastShowProgress, ToastSpec,
        ToastStack, ToastState, ToastStylePlugin, ToastTitle, ToastVariant,
        complete as complete_toast, progress as progress_toast, spawn as spawn_toast,
        spawn_error as spawn_toast_error,
    };
    pub use crate::toggle_group::{
        RadioButton, RadioGroup, ToggleGroup, ToggleGroupItem, ToggleGroupKind, ToggleGroupStyle,
        ToggleGroupStylePlugin, ToggleItem, spawn_toggle_group,
    };
    pub use crate::tooltip::{
        Tooltip, TooltipArrow, TooltipClosed, TooltipHover, TooltipOpened, TooltipPopup,
        TooltipPosition, TooltipShortcutExt, TooltipSide, TooltipStyle, TooltipStylePlugin,
    };
    pub use crate::tree_row::{
        ChevronState, TreeRow, TreeRowChevron, TreeRowExpanded, TreeRowHeader, TreeRowLabel,
        TreeRowSpec, TreeRowStyle, TreeRowStylePlugin, TreeRowSuffix, TreeRowTokens,
        spawn_tree_row,
    };
    pub use crate::{TemperaPlugins, TemperaSelfUpdatePlugin, TemperaSystems};
}

/// Asserts that the host supplied what tempera does not add on its behalf.
///
/// tempera never adds a Bevy plugin for you (see
/// `docs/design/002-bevy-native-architecture.md`). This plugin is the first in
/// [`TemperaPlugins`]; it adds nothing, and checks in [`Plugin::finish`] —
/// after every plugin has been built, so the order the host called
/// `add_plugins` in does not matter — that these are present:
///
/// - `InputFocusPlugin`, `InputDispatchPlugin` and the members of
///   `UiWidgetsPlugins` that tempera's widgets are built on (`Button`,
///   `Checkbox`, `RadioGroup`, `Slider`, `TextInput`, `Menu`, `Popover`,
///   `Dialog`, `ModalDialog`, `PointerFocus`). `DefaultPlugins` has them all.
/// - `bevy_feathers::FeathersCorePlugin` (add `FeathersPlugins`): it owns the
///   `UiTheme` repaint systems, so without it every themed node keeps the
///   default colour. `FeathersPlugins` also adds `TabNavigationPlugin`
///   (Tab / Shift+Tab focus traversal) and `CursorIconPlugin` (pointer cursor
///   over a widget), so the host does not add those separately.
/// - `bevy_resvg::plugin::SvgPlugin`: icons are SVG, and without the loader
///   every icon silently stays blank.
///
/// Feathers adds `TabNavigationPlugin` and `CursorIconPlugin` unguarded, so
/// tempera adding them would panic in an app that also uses Feathers.
pub struct TemperaCorePlugin;

impl Plugin for TemperaCorePlugin {
    fn build(&self, _app: &mut App) {}

    fn finish(&self, app: &mut App) {
        use bevy::input_focus::{InputDispatchPlugin, InputFocusPlugin};
        use bevy::ui_widgets as w;

        let mut missing: Vec<&'static str> = Vec::new();
        macro_rules! need {
            ($($p:ty => $name:expr),* $(,)?) => {
                $(if !app.is_plugin_added::<$p>() { missing.push($name); })*
            };
        }
        need!(
            InputFocusPlugin => "InputFocusPlugin",
            InputDispatchPlugin => "InputDispatchPlugin",
            bevy::input_focus::pointer_focus::PointerFocusPlugin => "PointerFocusPlugin",
            w::ButtonPlugin => "ButtonPlugin",
            w::CheckboxPlugin => "CheckboxPlugin",
            w::RadioGroupPlugin => "RadioGroupPlugin",
            w::SliderPlugin => "SliderPlugin",
            w::TabPlugin => "TabPlugin",
            w::TextInputPlugin => "TextInputPlugin",
            w::MenuPlugin => "MenuPlugin",
            w::popover::PopoverPlugin => "PopoverPlugin",
            w::DialogPlugin => "DialogPlugin",
            w::ModalDialogPlugin => "ModalDialogPlugin",
        );
        if !app.is_plugin_added::<bevy_feathers::FeathersCorePlugin>() {
            missing.push("FeathersCorePlugin");
        }
        if !app.is_plugin_added::<bevy_resvg::plugin::SvgPlugin>() {
            missing.push("SvgPlugin");
        }

        assert!(
            missing.is_empty(),
            "TemperaPlugins requires DefaultPlugins (or UiWidgetsPlugins + \
             InputFocusPlugin + InputDispatchPlugin), bevy_feathers' \
             FeathersPlugins (it paints the theme, and adds TabNavigationPlugin \
             and CursorIconPlugin) and bevy_resvg's SvgPlugin. Missing: {}",
            missing.join(", "),
        );
    }
}

/// Plugin group that registers the theme and every styled widget.
///
/// [`TemperaCorePlugin`] (which asserts the host's prerequisites) and
/// `TemperaThemePlugin` come first; the widget plugins follow. Like
/// `bevy_ui_widgets::UiWidgetsPlugins`, individual plugins can be disabled or
/// replaced through [`PluginGroup::set`] / `disable`, or the widget plugins can
/// be added one by one instead.
///
/// `TemperaThemePlugin` is added here and nowhere else; a widget plugin added on its
/// own expects the host to have added `TemperaThemePlugin`.
///
/// The host supplies Bevy's own plugins: `DefaultPlugins` already contains the
/// ones tempera needs, and the host adds `bevy_feathers`' `FeathersPlugins`
/// (the theme repaint, tab navigation, cursor icons) and `bevy_resvg`'s
/// `SvgPlugin`. See [`TemperaCorePlugin`] for what is checked.
///
/// ```ignore
/// use bevy::prelude::*;
/// use bevy_feathers::FeathersPlugins;
/// use bevy_resvg::plugin::SvgPlugin;
/// use bevy_tempera::TemperaPlugins;
///
/// App::new()
///     .add_plugins((DefaultPlugins, FeathersPlugins, SvgPlugin))
///     .add_plugins(TemperaPlugins)
///     .run();
/// ```
#[derive(Default)]
pub struct TemperaPlugins;

impl PluginGroup for TemperaPlugins {
    fn build(self) -> PluginGroupBuilder {
        let group = PluginGroupBuilder::start::<Self>()
            .add(TemperaCorePlugin)
            .add(bevy_tempera_widgets::TemperaWidgetsPlugin)
            .add(theme::TemperaThemePlugin)
            .add(context_menu::ContextMenuStylePlugin)
            .add(button::ButtonStylePlugin)
            .add(slider::SliderStylePlugin)
            .add(card::CardStylePlugin)
            .add(checkbox::CheckboxStylePlugin)
            .add(switch::SwitchStylePlugin)
            .add(toggle_group::ToggleGroupStylePlugin)
            .add(separator::SeparatorStylePlugin)
            .add(progress::ProgressStylePlugin)
            .add(kbd::KbdStylePlugin)
            .add(tabs::TabsStylePlugin)
            .add(dialog::DialogStylePlugin)
            .add(dropdown_menu::DropdownMenuStylePlugin)
            .add(text_input::TextInputStylePlugin)
            .add(number_field::NumberFieldStylePlugin)
            .add(tooltip::TooltipStylePlugin)
            .add(toast::ToastStylePlugin)
            .add(command::CommandStylePlugin)
            .add(tree_row::TreeRowStylePlugin)
            .add(list_row::ListRowStylePlugin)
            .add(setting_row::SettingRowStylePlugin)
            .add(select::SelectStylePlugin);
        // `bevy_tempera_input` and `bevy_tempera_dock` are optional integrations: their
        // plugins are in the group only when the matching feature is on. The
        // base plugins (`TemperaInputPlugin`, `TemperaDockPlugin`) are the
        // host's to add; these only dress them.
        #[cfg(feature = "input")]
        let group = group.add(input::TemperaInputStylePlugin);
        #[cfg(feature = "dock")]
        let group = group.add(dock::TemperaDockStylePlugin);
        group
    }
}

/// System sets for tempera's `Update` systems, so a host can order its own
/// systems against them.
///
/// Membership only: tempera does not configure ordering between these sets,
/// beyond the ordering its systems already have internally.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TemperaSystems {
    /// Derives theme-dependent resources (for example `MenuTokens`) from the
    /// palette.
    Tokens,
    /// Re-applies colours and other palette- or state-driven styling to nodes.
    Repaint,
    /// Keeps a widget's nodes in step with its state: indicator and thumb
    /// positions, buffers, toast layout.
    Sync,
    /// The command palette's filtering and focus systems.
    Command,
    /// The context menu's row highlight.
    ContextMenu,
}

/// Run condition for a widget's repaint system: true when [`ColorPalette`]
/// changed, any `W` was just spawned, any entity's [`Hovered`](bevy::picking::hover::Hovered)
/// state changed, or [`Pressed`](bevy::ui::Pressed) was added or removed.
pub(crate) fn repaint_needed<W: Component>(
    palette: Res<theme::ColorPalette>,
    touched: Query<
        (),
        (
            With<W>,
            Or<(
                Changed<bevy::picking::hover::Hovered>,
                Added<bevy::ui::Pressed>,
                Added<W>,
            )>,
        ),
    >,
    mut removed_pressed: RemovedComponents<bevy::ui::Pressed>,
) -> bool {
    let released = !removed_pressed.is_empty();
    removed_pressed.clear();
    palette.is_changed() || !touched.is_empty() || released
}

/// [`repaint_needed`] for a widget with extra per-entity change triggers `F`
/// (e.g., `Changed<Checked>`, `Changed<InteractionDisabled>`). Also triggers
/// when [`InteractionDisabled`](bevy::ui::InteractionDisabled) is removed.
pub(crate) fn repaint_needed_on<W: Component, F: bevy::ecs::query::QueryFilter + 'static>(
    palette: Res<theme::ColorPalette>,
    touched: Query<
        (),
        (
            With<W>,
            Or<(
                Changed<bevy::picking::hover::Hovered>,
                Added<bevy::ui::Pressed>,
                Added<W>,
                F,
            )>,
        ),
    >,
    mut removed_pressed: RemovedComponents<bevy::ui::Pressed>,
    mut removed_disabled: RemovedComponents<bevy::ui::InteractionDisabled>,
) -> bool {
    let released = !removed_pressed.is_empty();
    removed_pressed.clear();
    let reenabled = !removed_disabled.is_empty();
    removed_disabled.clear();
    palette.is_changed() || !touched.is_empty() || released || reenabled
}

/// True when [`Checked`](bevy::ui::Checked) was removed from a `W`.
///
/// `Changed<Checked>` cannot see a removal, so a checkbox or switch unchecked
/// from code needs this alongside it.
pub(crate) fn checked_removed_on<W: Component>(
    mut removed: RemovedComponents<bevy::ui::Checked>,
    widgets: Query<(), With<W>>,
) -> bool {
    removed.read().filter(|e| widgets.contains(*e)).count() > 0
}

#[cfg(test)]
mod umbrella_tests {
    /// `TemperaPlugins` registers every widget plugin the crate ships.
    ///
    /// # The bug this exists for
    ///
    /// `select` was missing from the list for its whole life. Nothing failed
    /// loudly: `spawn_select` builds the widget from a `SelectStyle` system
    /// param, so a select *looked* right the moment it was spawned. Only its
    /// systems were absent — so it never repainted on a theme change, and in
    /// a light theme its value went white-on-white and the control read as
    /// empty.
    ///
    /// Every widget's own test adds its plugin explicitly, which is exactly
    /// why none of them could catch this — the gap is only visible to a host
    /// that adds the umbrella and nothing else, which is what every real
    /// consumer does.
    ///
    /// Listed by hand rather than derived: a `Plugin` impl cannot be
    /// enumerated at runtime, so this is a checklist, and adding a widget
    /// means adding a line here. That is the point — the line is the thing
    /// that was forgotten.
    #[test]
    fn the_umbrella_registers_every_widget_plugin() {
        // The umbrella's sub-plugins reach for assets and messages at build
        // time, so the bevy floor has to be under it before it is added.
        let mut app = crate::test_support::host_app();
        app.add_plugins(crate::TemperaPlugins);

        macro_rules! assert_added {
            ($($p:ty),* $(,)?) => {
                $(assert!(
                    app.is_plugin_added::<$p>(),
                    "`TemperaPlugins` does not add `{}` — a host that adds only \
                     the umbrella gets the widget's spawn helper but none of \
                     its systems",
                    stringify!($p),
                );)*
            };
        }

        assert_added!(
            crate::TemperaCorePlugin,
            crate::button::ButtonStylePlugin,
            crate::card::CardStylePlugin,
            crate::checkbox::CheckboxStylePlugin,
            crate::command::CommandStylePlugin,
            crate::context_menu::ContextMenuStylePlugin,
            crate::dialog::DialogStylePlugin,
            crate::dropdown_menu::DropdownMenuStylePlugin,
            crate::kbd::KbdStylePlugin,
            crate::list_row::ListRowStylePlugin,
            crate::number_field::NumberFieldStylePlugin,
            crate::progress::ProgressStylePlugin,
            crate::select::SelectStylePlugin,
            crate::separator::SeparatorStylePlugin,
            crate::setting_row::SettingRowStylePlugin,
            crate::slider::SliderStylePlugin,
            crate::switch::SwitchStylePlugin,
            crate::tabs::TabsStylePlugin,
            crate::text_input::TextInputStylePlugin,
            crate::toast::ToastStylePlugin,
            crate::toggle_group::ToggleGroupStylePlugin,
            crate::tooltip::TooltipStylePlugin,
            crate::tree_row::TreeRowStylePlugin,
        );
    }
}

#[cfg(test)]
mod styled_widgets_tests {
    use bevy::prelude::*;

    use crate::theme::{Base, StyledNode, TemperaThemePlugin, ThemeConfig};

    /// Every widget that declares a `StyledNode` follows a base change.
    ///
    /// Converted so far: `card`, `checkbox`, `select`, `text_input`,
    /// `toggle_group`. Deliberately not, each for its own reason —
    /// `list_row`/`tree_row`/`setting_row` read host-overridable `*Tokens`
    /// resources that a `StyledNode` would silently bypass (their defaults
    /// should derive from the scale instead); `progress` computes its radius
    /// from its own height, which a step cannot express; `separator` takes a
    /// caller-supplied length; and `slider`/`switch`/`tabs`/`tooltip` animate
    /// `Node` fields every frame and need checking against these writes.
    ///
    /// Spawning each widget properly needs its own `*Style` bundle and a
    /// pile of arguments, so this asserts the property one level down: a
    /// `StyledNode` on any entity resolves against the live theme. What each
    /// widget declares is checked by its own tests; what this pins is that
    /// declaring anything at all is enough to become reactive.
    #[test]
    fn declaring_a_styled_node_is_enough_to_follow_the_theme() {
        let mut app = App::new();
        app.add_plugins(TemperaThemePlugin);

        let e = app
            .world_mut()
            .spawn((
                StyledNode::new().padding_x(crate::theme::Step::new(2)),
                Node::default(),
            ))
            .id();
        app.update();
        assert_eq!(
            app.world().get::<Node>(e).unwrap().padding.left,
            Val::Px(8.0)
        );

        let coarse = ThemeConfig {
            base: Base::EIGHT,
            ..default()
        };
        app.insert_resource(coarse);
        app.update();

        assert_eq!(
            app.world().get::<Node>(e).unwrap().padding.left,
            Val::Px(16.0)
        );
    }
}

#[cfg(test)]
mod token_scale_tests {
    use crate::list_row::ListRowTokens;
    use crate::setting_row::SettingRowTokens;
    use crate::theme::{Base, Scale};
    use crate::tree_row::TreeRowTokens;

    #[test]
    fn the_generated_defaults_are_the_shipped_values() {
        // This change is meant to be invisible: the defaults are now named
        // steps rather than literals, and at base 4 they must land on
        // exactly what they always were.
        let l = ListRowTokens::default();
        assert_eq!(
            (
                l.padding_x,
                l.padding_y,
                l.row_gap,
                l.column_gap,
                l.corner_radius
            ),
            (24.0, 8.0, 12.0, 16.0, 2.0)
        );

        let t = TreeRowTokens::default();
        assert_eq!((t.indent_step, t.corner_radius), (8.0, 2.0));
        assert_eq!(
            (t.height, t.icon_size),
            (22.0, 14.0),
            "the strays stayed put"
        );

        let s = SettingRowTokens::default();
        assert_eq!((s.padding_x, s.padding_y, s.row_gap), (24.0, 8.0, 12.0));
        assert_eq!(
            (s.section_gap, s.row_height, s.control_width),
            (18.0, 36.0, 200.0),
            "the off-scale values stayed put"
        );
    }

    #[test]
    fn a_coarser_base_scales_the_generated_fields_and_leaves_the_rest() {
        // What generating the defaults buys: one input moves and the values
        // that answer to the grid follow, while content measures and
        // deliberately off-scale figures do not.
        let coarse = Scale::new(Base::EIGHT);
        let l = ListRowTokens::from_scale(coarse);
        let base4 = ListRowTokens::default();

        assert_eq!(l.padding_x, base4.padding_x * 2.0);
        assert_eq!(l.row_gap, base4.row_gap * 2.0);
        assert_eq!(
            l.trail_min_width, base4.trail_min_width,
            "a content measure does not follow the grid"
        );

        let s = SettingRowTokens::from_scale(coarse);
        assert_eq!(s.padding_y, SettingRowTokens::default().padding_y * 2.0);
        assert_eq!(s.control_width, 200.0);
        assert_eq!(s.row_height, 36.0, "an off-scale height is not swept along");
    }

    #[test]
    fn the_scale_reads_added_in_the_sweep_land_on_their_old_values() {
        // The last pass routed a batch of literals through the scale —
        // command's 4/12/16/24/6/8, number_field's 28 and 8, dialog's close
        // radius 4. Every one is a step, and at the default base each must
        // return exactly what it replaced or the change stopped being
        // invisible.
        use crate::theme::{Scale, Step};
        let s = Scale::new(Base::default());
        let at = |n: i8| s.at(Step::new(n)).get();
        assert_eq!(
            (at(0), at(1), at(2), at(3), at(4), at(5)),
            (4.0, 6.0, 8.0, 12.0, 16.0, 24.0)
        );
    }

    #[test]
    fn overriding_a_token_still_works() {
        // The reason these stay `Resource`s with public fields. Generating a
        // default must not turn a tunable into a fixed value — a host that
        // wants a denser row still writes one.
        let l = ListRowTokens {
            padding_x: 6.0,
            ..Default::default()
        };
        assert_eq!(l.padding_x, 6.0);
        assert_eq!(l.row_gap, 12.0, "the rest still comes from the scale");
    }
}
