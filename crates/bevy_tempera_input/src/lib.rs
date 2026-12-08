#![cfg_attr(docsrs, feature(doc_cfg))]
//! Keybinds and commands for a content-agnostic application shell: declarative
//! chords, rebindable persistence and a command registry. The app supplies the
//! meaning. Chords are matched here against `ButtonInput<KeyCode>`, not with
//! `leafwing-input-manager`.
//!
//! # Key types
//!
//! - [`Chord`]: platform-aware chord spelling; `Cmd` is Super on macOS and Control
//!   elsewhere.
//! - Commands are entities carrying an id, label, chord, handler and optional
//!   condition, so one registration feeds the palette, the keybinding, the settings
//!   UI and tooltip hints.
//! - Persistence is keyed on command id, so adding or removing actions never
//!   corrupts saved keybinds.
//! - Conditions are ordinary Bevy run conditions (`.and()`, `not()` compose), so
//!   two commands can share a chord and disambiguate on application state rather
//!   than on focus.
//! - While a text field has focus, its own input does not dispatch; see
//!   [`dispatch_commands`], `DispatchWhileTyping` and `FiresWhileTyping`.

#![forbid(unsafe_code)]

pub mod binding;
pub mod capture;
pub mod chord;
pub mod command;
pub mod condition;
pub mod dispatch;
pub mod persist;
pub mod plugin;

pub use chord::{
    Chord, SerializedChord, alt, cmd_shift, key, keycode_to_name, multi, name_to_keycode, shift,
};
// `chord::cmd` (the chord constructor) and `command::cmd` (the bundle helper)
// would collide at the root, and the bundle helper is the one call sites reach
// for constantly. Chords stay reachable as `chord::cmd(..)`.
pub use binding::{Binding, RebindError, rebind, reset_binding, resolve};
pub use capture::{ChordCapture, ChordCaptured, capture_chord};
pub use chord::cmd as cmd_chord;
pub use command::{
    AppCommandExt, BindScope, Command, CommandId, CommandLabel, CommandMarker, CommandRegistry,
    HeldPayload, Keybind, OnPress, OnRelease, cmd, dyn_cmd, fire, fire_by_id, on_press,
    on_press_held, on_release,
};
pub use condition::{Priority, When};
pub use dispatch::{
    DispatchWhileTyping, FiresWhileTyping, HeldClaims, dispatch_commands, drain_held_claims,
};
pub use persist::{SavedKeybinds, ScopeOverrides};
pub use plugin::TemperaInputPlugin;
