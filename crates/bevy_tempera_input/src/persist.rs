//! User keybind customizations (data model only — no filesystem I/O).
//!
//! # Why the key is a command id
//!
//! Overrides are stored as `command_id -> chords`, never `action -> chords`.
//! An action enum is a compile-time artifact of one build: reorder it, rename
//! a variant, or split a scope, and every stored binding silently points at
//! the wrong thing. A command id is a string the author chose and is expected
//! to keep stable, so an unknown id at load time is *ignorable* — the binding
//! just falls back to its default — rather than actively wrong.
//!
//! # The host owns persistence
//!
//! [`SavedKeybinds`] derives [`Serialize`] and [`Deserialize`] and knows nothing
//! about file paths, directories, or serialization formats. A host that loads
//! saved overrides from disk (JSON, RON, TOML, async fetch, etc.) inserts the
//! resulting [`SavedKeybinds`] resource before or alongside
//! [`TemperaInputPlugin`](crate::TemperaInputPlugin).

use std::collections::HashMap;

use bevy::prelude::{Reflect, ReflectDefault, ReflectResource, Resource};
use serde::{Deserialize, Serialize};

use crate::chord::SerializedChord;

/// Overrides for one scope: `command_id -> the chords bound to it`.
///
/// An empty vec is meaningful — it records "the user unbound this", which is
/// different from "the user never touched it" (an absent key).
pub type ScopeOverrides = HashMap<String, Vec<SerializedChord>>;

/// Every user keybind override, grouped by scope.
///
/// Anything absent falls back to the binding declared at registration.
///
/// The scope key is an open string rather than a fixed set of fields. The
/// original implementation had seven named struct fields (`global`,
/// `timeline`, `piano_roll`, …), which meant this type — and its file format —
/// had to change whenever the application grew a new scope. That is precisely
/// the coupling tempera exists to remove.
#[derive(Resource, Debug, Clone, Default, Serialize, Deserialize, Reflect)]
#[reflect(Resource, Default)]
#[serde(transparent)]
pub struct SavedKeybinds {
    /// Overrides by scope name (`global`, or whatever [`BindScope`](crate::command::BindScope) names).
    pub scopes: HashMap<String, ScopeOverrides>,
}

impl SavedKeybinds {
    /// Overrides for one scope, or an empty map if the scope is untouched.
    pub fn scope(&self, scope: &str) -> Option<&ScopeOverrides> {
        self.scopes.get(scope)
    }

    /// Record an override. Pass an empty `chords` to record "unbound".
    pub fn set(&mut self, scope: &str, command_id: &str, chords: Vec<SerializedChord>) {
        self.scopes
            .entry(scope.to_owned())
            .or_default()
            .insert(command_id.to_owned(), chords);
    }

    /// Forget an override, restoring the registered default.
    pub fn clear(&mut self, scope: &str, command_id: &str) {
        if let Some(overrides) = self.scopes.get_mut(scope) {
            overrides.remove(command_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_then_read_back() {
        let mut saved = SavedKeybinds::default();
        saved.set("global", "edit.undo", vec![vec!["Cmd".into(), "Z".into()]]);

        let scope = saved.scope("global").expect("scope present");
        assert_eq!(scope["edit.undo"], vec![vec!["Cmd", "Z"]]);
    }

    #[test]
    fn unbound_and_untouched_are_different() {
        let mut saved = SavedKeybinds::default();
        saved.set("global", "edit.undo", vec![]);

        // Explicitly unbound: present, but with no chords.
        assert_eq!(
            saved.scope("global").unwrap().get("edit.undo"),
            Some(&vec![])
        );
        // Never touched: absent, so the registered default applies.
        assert_eq!(saved.scope("global").unwrap().get("edit.redo"), None);
    }

    #[test]
    fn clear_restores_the_default() {
        let mut saved = SavedKeybinds::default();
        saved.set("global", "edit.undo", vec![vec!["Cmd".into(), "Y".into()]]);
        saved.clear("global", "edit.undo");
        assert!(saved.scope("global").unwrap().get("edit.undo").is_none());
    }

    #[test]
    fn json_shape_is_scope_keyed() {
        let mut saved = SavedKeybinds::default();
        saved.set("global", "edit.undo", vec![vec!["Cmd".into(), "Z".into()]]);

        let json = serde_json::to_string(&saved).unwrap();
        // `#[serde(transparent)]` means the map is the document — no wrapper
        // object — so the file reads as {scope: {command: [[key,…]]}}.
        assert_eq!(json, r#"{"global":{"edit.undo":[["Cmd","Z"]]}}"#);

        let back: SavedKeybinds = serde_json::from_str(&json).unwrap();
        assert_eq!(
            back.scope("global").unwrap()["edit.undo"],
            vec![vec!["Cmd", "Z"]]
        );
    }
}
