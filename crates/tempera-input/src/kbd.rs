//! How a chord is spelled on screen.
//!
//! [`Chord`](crate::Chord) is *declarative* — `Chord::Cmd(KeyS)` is Cmd+S on
//! macOS and Ctrl+S everywhere else, resolved at use. [`KbdChord`] is what that
//! resolves **to** for display: a flat list of concrete [`KeyCode`]s, each
//! knowing its own glyph.
//!
//! The two are not duplicates and neither replaces the other. A binding is
//! stored declaratively so it survives crossing platforms; a rendered keycap
//! has to name the actual key the user will press.
//!
//! # Why this lives here and not with the widget that draws it
//!
//! `⌘` for [`KeyCode::SuperLeft`] and `⏎` for [`KeyCode::Enter`] is keyboard
//! vocabulary, not styling — nothing about it depends on a palette, a font or a
//! layout. It sat in `tempera-widgets` beside `spawn_kbd`, which meant
//! `tempera-input` depended on the whole widget library to name one `Vec`, and
//! made a *keycap* the only thing that could describe a key.
//!
//! Now the vocabulary is here and the widgets read it. `spawn_kbd` and
//! `spawn_chord_inline` stay in `tempera-widgets` — those genuinely are
//! rendering, and they take a [`KbdChord`] like any other input.

use bevy::input::keyboard::KeyCode;

/// Whether a [`KeyCode`] is a modifier key (`Super`, `Shift`, `Alt`, `Control`).
pub fn is_modifier(k: KeyCode) -> bool {
    matches!(
        k,
        KeyCode::SuperLeft
            | KeyCode::SuperRight
            | KeyCode::ShiftLeft
            | KeyCode::ShiftRight
            | KeyCode::AltLeft
            | KeyCode::AltRight
            | KeyCode::ControlLeft
            | KeyCode::ControlRight
    )
}

/// A chord as a list of drawable keys.
///
/// Build it with [`Self::new`] plus [`Self::with`], from a single `KeyCode`
/// via `From`, or by lowering a declarative [`Chord`](crate::Chord).
///
/// `PartialEq` so a consumer can tell whether the chord it is showing is still
/// the chord that is bound — comparing the rendered form is the only way to ask
/// that without re-deriving both sides.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KbdChord(pub Vec<KeyCode>);

impl KbdChord {
    /// Empty chord.
    pub fn new() -> Self {
        Self(Vec::new())
    }

    /// Single key, no modifiers.
    pub fn key(k: KeyCode) -> Self {
        Self(vec![k])
    }

    /// Append a key.
    #[must_use]
    pub fn with(mut self, key: KeyCode) -> Self {
        self.0.push(key);
        self
    }

    /// The keys in display order — modifiers first, then non-modifier keys —
    /// independent of the order they were added in.
    pub fn render_order(&self) -> impl Iterator<Item = &KeyCode> {
        let (mods, keys): (Vec<&KeyCode>, Vec<&KeyCode>) =
            self.0.iter().partition(|k| is_modifier(**k));
        mods.into_iter().chain(keys)
    }
}

impl From<KeyCode> for KbdChord {
    fn from(k: KeyCode) -> Self {
        Self::key(k)
    }
}

/// Display text for a `KeyCode`.
pub fn key_glyph(k: KeyCode) -> String {
    use KeyCode::*;
    let s: &str = match k {
        // Modifier sides.
        SuperLeft | SuperRight => "⌘",
        ShiftLeft | ShiftRight => "⇧",
        AltLeft | AltRight => "⌥",
        ControlLeft | ControlRight => "⌃",

        // Common named keys.
        Enter | NumpadEnter => "⏎",
        Backspace => "⌫",
        Delete => "⌦",
        Escape => "⎋",
        Tab => "⇥",
        CapsLock => "⇪",
        ArrowUp => "↑",
        ArrowDown => "↓",
        ArrowLeft => "←",
        ArrowRight => "→",
        PageUp => "⇞",
        PageDown => "⇟",
        Home => "↖",
        End => "↘",
        Space => "␣",

        // Punctuation. Without these a binding on `Cmd+,` — the conventional
        // Preferences shortcut — renders as "⌘ Comma", because the fallback
        // below strips only the `Key`/`Digit` prefixes and a punctuation
        // variant is already prefix-free. The Debug name is a legible word,
        // which is exactly why this was easy to miss: nothing looked broken,
        // it just did not look like a keyboard.
        Comma => ",",
        Period => ".",
        Semicolon => ";",
        Quote => "'",
        Backquote => "`",
        Slash => "/",
        Backslash => "\\",
        Minus => "-",
        Equal => "=",
        BracketLeft => "[",
        BracketRight => "]",

        // Letters and digits — strip the `Key`/`Digit` prefix from the Debug
        // repr (`KeyS` → `S`, `Digit5` → `5`). Anything unrecognised falls
        // through to its Debug form.
        _ => return strip_key_prefix(format!("{k:?}")),
    };
    s.to_string()
}

fn strip_key_prefix(s: String) -> String {
    if let Some(rest) = s.strip_prefix("Key") {
        return rest.to_string();
    }
    if let Some(rest) = s.strip_prefix("Digit") {
        return rest.to_string();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_render_before_keys_whatever_the_build_order() {
        // `Cmd S`, never `S Cmd` — the reading order is a property of the
        // chord, not of how the caller happened to assemble it.
        let chord = KbdChord::new()
            .with(KeyCode::KeyS)
            .with(KeyCode::SuperLeft);

        let glyphs: Vec<String> = chord.render_order().map(|k| key_glyph(*k)).collect();
        assert_eq!(glyphs, ["⌘", "S"]);
    }

    #[test]
    fn a_letter_loses_its_keycode_prefix() {
        assert_eq!(key_glyph(KeyCode::KeyS), "S");
        assert_eq!(key_glyph(KeyCode::Digit5), "5");
    }

    #[test]
    fn both_sides_of_a_modifier_draw_the_same() {
        assert_eq!(
            key_glyph(KeyCode::SuperLeft),
            key_glyph(KeyCode::SuperRight)
        );
    }

    #[test]
    fn an_unnamed_key_falls_back_to_its_debug_form() {
        // Better a readable "F13" than an empty chip.
        assert_eq!(key_glyph(KeyCode::F13), "F13");
    }
}

#[cfg(test)]
mod punctuation_tests {
    use super::key_glyph;
    use bevy::prelude::KeyCode;

    #[test]
    fn punctuation_keys_render_as_symbols_not_words() {
        // Found by looking at a screenshot, not by a test: `Cmd+,` — the
        // conventional Preferences shortcut — rendered as "⌘ Comma". Nothing
        // was broken enough to fail, because the Debug name of a punctuation
        // variant is a perfectly legible English word. It just did not look
        // like a keyboard.
        for (key, want) in [
            (KeyCode::Comma, ","),
            (KeyCode::Period, "."),
            (KeyCode::Semicolon, ";"),
            (KeyCode::Slash, "/"),
            (KeyCode::Minus, "-"),
            (KeyCode::Equal, "="),
            (KeyCode::BracketLeft, "["),
            (KeyCode::BracketRight, "]"),
            (KeyCode::Quote, "'"),
            (KeyCode::Backquote, "`"),
            (KeyCode::Backslash, "\\"),
        ] {
            assert_eq!(
                key_glyph(key),
                want,
                "{key:?} still renders as its Debug name"
            );
        }
    }

    #[test]
    fn the_debug_fallback_still_covers_unmapped_keys() {
        // The fallback is not dead — it is what makes an unmapped key legible
        // rather than blank, and adding the punctuation arms above must not
        // have shadowed it.
        assert_eq!(key_glyph(KeyCode::F7), "F7");
        assert_eq!(key_glyph(KeyCode::KeyQ), "Q");
        assert_eq!(key_glyph(KeyCode::Digit3), "3");
    }
}
