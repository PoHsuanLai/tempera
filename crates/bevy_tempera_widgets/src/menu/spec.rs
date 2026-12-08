//! The menu request model: what a caller hands over to open a menu.
//!
//! Colour-free data, so it lives with the behaviour. How a row looks is the
//! styled layer's business.

use bevy::prelude::*;

/// One menu entry.
///
/// `id` is a string handle echoed back via [`MenuItemActivated`](super::MenuItemActivated);
/// useful for callers that route by name. `origin` carries an optional ECS
/// entity that owns the item's *definition* (a registry entity, or any
/// caller-side identity); when set, the same entity is reported on activation
/// so callers can attach behaviour to it and skip the string lookup.
#[derive(Debug, Clone, PartialEq, Reflect)]
pub struct MenuItemSpec {
    /// Handle echoed back in [`MenuItemActivated`](super::MenuItemActivated).
    pub id: String,
    /// Text shown on the row.
    pub label: String,
    /// Display segments of a keyboard shortcut, e.g. `["⌘", "S"]`.
    pub shortcut: Option<Vec<String>>,
    /// Draw the row in the destructive colour.
    pub destructive: bool,
    /// Draw a separator above the row.
    pub separator_before: bool,
    /// If false the row is greyed out and cannot be activated.
    pub enabled: bool,
    /// Optional caller-side "definition" entity, echoed back via
    /// [`MenuItemActivated::origin`](super::MenuItemActivated::origin).
    pub origin: Option<Entity>,
    /// Child items. When non-empty the row has a submenu, opened on hover.
    pub children: Vec<MenuItemSpec>,
}

impl MenuItemSpec {
    /// An enabled item with this id and an empty label.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: String::new(),
            shortcut: None,
            destructive: false,
            separator_before: false,
            enabled: true,
            origin: None,
            children: Vec::new(),
        }
    }

    /// Attach a caller-side definition entity.
    #[must_use]
    pub fn origin(mut self, entity: Entity) -> Self {
        self.origin = Some(entity);
        self
    }

    /// Sets the row text.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Show a shortcut, as display segments, beside the label. The styled
    /// layer adds `shortcut(chord)`, which takes anything a `KbdChord` can be
    /// made from.
    #[must_use]
    pub fn shortcut_chips(mut self, chips: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.shortcut = Some(chips.into_iter().map(Into::into).collect());
        self
    }

    /// Marks the item destructive.
    #[must_use]
    pub const fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    /// Puts a separator above the item.
    #[must_use]
    pub const fn separator_before(mut self) -> Self {
        self.separator_before = true;
        self
    }

    /// Disables the item.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }

    /// Gives the item a submenu.
    #[must_use]
    pub fn children(mut self, items: Vec<MenuItemSpec>) -> Self {
        self.children = items;
        self
    }

    /// Whether the item opens a submenu.
    pub fn has_children(&self) -> bool {
        !self.children.is_empty()
    }
}

/// Complete menu open request: where to open and what to show.
#[derive(Debug, Clone, Reflect)]
pub struct MenuRequest {
    /// Position, in logical pixels with a top-left origin, in the UI space of
    /// the render target the menu opens on. The menu's top-left corner lands
    /// here when it fits; `Popover` flips it to the other side of this point
    /// at a window edge.
    pub anchor: Vec2,
    /// The rows, top to bottom.
    pub items: Vec<MenuItemSpec>,
    /// The camera whose render target the menu opens on. `None` is Bevy's
    /// default UI camera. A host with several windows passes the camera the
    /// pointer was over (`ComputedUiTargetCamera` on the clicked node).
    pub camera: Option<Entity>,
    /// Hover delays for this menu's submenus.
    pub timings: super::SubmenuTimings,
}

impl MenuRequest {
    /// A request to open `items` at `anchor`.
    pub fn new(anchor: Vec2, items: Vec<MenuItemSpec>) -> Self {
        Self {
            anchor,
            items,
            camera: None,
            timings: super::SubmenuTimings::default(),
        }
    }

    /// Open on a specific camera's render target.
    #[must_use]
    pub fn on_camera(mut self, camera: Entity) -> Self {
        self.camera = Some(camera);
        self
    }
}
