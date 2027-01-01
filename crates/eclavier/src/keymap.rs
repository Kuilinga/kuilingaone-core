//! Physical keyboard shortcut mapping and ANB character tables.

use crate::diacritic::{CHAR_GLOTTAL, Diacritic};
use crate::{Action, AnbLanguage, TriggerMode};

/// Modifier state accompanying a physical keystroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    /// Left or generic Alt key.
    pub alt: bool,
    /// Right Alt (`AltGr`, or `Ctrl+Alt` on Windows).
    pub alt_gr: bool,
    /// Shift key (selects uppercase ANB letters).
    pub shift: bool,
    /// Control key (must be `false` unless part of Windows `AltGr`).
    pub ctrl: bool,
    /// Command / Super / Meta key (never intercepted).
    pub command: bool,
}

impl Modifiers {
    /// Whether this modifier combination activates E-Clavier under `mode`.
    #[must_use]
    pub const fn triggers(self, mode: TriggerMode) -> bool {
        if self.command {
            return false;
        }
        match mode {
            TriggerMode::AltGrOnly => self.alt_gr,
            TriggerMode::AltOrAltGr => self.alt_gr || (self.alt && !self.ctrl),
        }
    }
}

/// Physical keyboard layout preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum KeyboardPreset {
    /// Standard QWERTY / generic mapping (`AltGr+'` for glottal stop `ʼ`).
    #[default]
    Standard,
    /// French AZERTY-friendly preset: keeps all standard keys and also maps
    /// `AltGr+K` to the glottal stop `ʼ` to avoid colliding with the `4`/`'` key.
    Azerty,
}

impl KeyboardPreset {
    /// Human-readable label for menus and toolbars.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Azerty => "AZERTY",
        }
    }
}

/// Human-readable shortcut entry for help menus and tooltips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutHint {
    pub key_label: &'static str,
    pub output: &'static str,
    pub description: &'static str,
}

/// Logical key pressed on a physical QWERTY or AZERTY keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ShortcutKey {
    B,
    D,
    E,
    G,
    I,
    K,
    N,
    O,
    U,
    Y,
    Apostrophe,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
}

/// A physical keystroke passed into [`map_shortcut`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyStroke {
    pub key: ShortcutKey,
    pub modifiers: Modifiers,
}

/// Return the 5 dynamic ANB special keys for `language` and `shift` state.
/// Returns `None` when `language` is [`AnbLanguage::Off`].
#[must_use]
pub const fn active_special_keys(language: AnbLanguage, shift: bool) -> Option<[char; 5]> {
    match (language, shift) {
        (AnbLanguage::Off, _) => None,
        (AnbLanguage::Moore, false) => Some(['ɛ', 'ɩ', 'ʋ', CHAR_GLOTTAL, 'ŋ']),
        (AnbLanguage::Moore, true) => Some(['Ɛ', 'Ɩ', 'Ʋ', CHAR_GLOTTAL, 'Ŋ']),
        (AnbLanguage::Dioula, false) => Some(['ɛ', 'ɔ', 'ɲ', 'ŋ', CHAR_GLOTTAL]),
        (AnbLanguage::Dioula, true) => Some(['Ɛ', 'Ɔ', 'Ɲ', 'Ŋ', CHAR_GLOTTAL]),
        (AnbLanguage::Fulfulde, false) => Some(['ɓ', 'ɗ', 'ƴ', 'ŋ', 'ɲ']),
        (AnbLanguage::Fulfulde, true) => Some(['Ɓ', 'Ɗ', 'Ƴ', 'Ŋ', 'Ɲ']),
    }
}

/// Map a physical keystroke to an [`Action`] for `language` and `mode` using
/// [`KeyboardPreset::Standard`].
#[must_use]
pub const fn map_shortcut(language: AnbLanguage, mode: TriggerMode, stroke: KeyStroke) -> Option<Action> {
    map_shortcut_with_preset(language, mode, KeyboardPreset::Standard, stroke)
}

/// Map a physical keystroke to an [`Action`] for `language`, `mode`, and `preset`.
///
/// Shortcut table (with `AltGr`, or `Alt` when [`TriggerMode::AltOrAltGr`]):
/// - `e` → `ɛ` / `Ɛ` (Mooré, Dioula)
/// - `i` → `ɩ` / `Ɩ` (Mooré)
/// - `u` → `ʋ` / `Ʋ` (Mooré)
/// - `o` → `ɔ` / `Ɔ` (Dioula)
/// - `n` → `ŋ` / `Ŋ` (Mooré, Dioula, Fulfulde)
/// - `g` → `ɲ` / `Ɲ` (Dioula, Fulfulde)
/// - `b` → `ɓ` / `Ɓ` (Fulfulde)
/// - `d` → `ɗ` / `Ɗ` (Fulfulde)
/// - `y` → `ƴ` / `Ƴ` (Fulfulde)
/// - `'` (and `k` in [`KeyboardPreset::Azerty`]) → `ʼ` (U+02BC glottal stop — Mooré, Dioula)
/// - `1` / `2` / `3` / `4` → low / high / circumflex / nasal combining mark
#[must_use]
pub const fn map_shortcut_with_preset(language: AnbLanguage, mode: TriggerMode, preset: KeyboardPreset, stroke: KeyStroke) -> Option<Action> {
    if !language.is_active() || !stroke.modifiers.triggers(mode) {
        return None;
    }

    // Diacritics are shared across all active ANB languages.
    match stroke.key {
        ShortcutKey::Digit1 => return Some(Action::InsertDiacritic(Diacritic::LowTone)),
        ShortcutKey::Digit2 => return Some(Action::InsertDiacritic(Diacritic::HighTone)),
        ShortcutKey::Digit3 => return Some(Action::InsertDiacritic(Diacritic::CircumflexTone)),
        ShortcutKey::Digit4 => return Some(Action::InsertDiacritic(Diacritic::Nasal)),
        _ => {}
    }

    let shift = stroke.modifiers.shift;
    let ch = match (language, stroke.key) {
        (AnbLanguage::Moore, ShortcutKey::E) | (AnbLanguage::Dioula, ShortcutKey::E) => {
            if shift {
                'Ɛ'
            } else {
                'ɛ'
            }
        }
        (AnbLanguage::Moore, ShortcutKey::I) => {
            if shift {
                'Ɩ'
            } else {
                'ɩ'
            }
        }
        (AnbLanguage::Moore, ShortcutKey::U) => {
            if shift {
                'Ʋ'
            } else {
                'ʋ'
            }
        }
        (AnbLanguage::Dioula, ShortcutKey::O) => {
            if shift {
                'Ɔ'
            } else {
                'ɔ'
            }
        }
        (AnbLanguage::Moore | AnbLanguage::Dioula | AnbLanguage::Fulfulde, ShortcutKey::N) => {
            if shift {
                'Ŋ'
            } else {
                'ŋ'
            }
        }
        (AnbLanguage::Dioula | AnbLanguage::Fulfulde, ShortcutKey::G) => {
            if shift {
                'Ɲ'
            } else {
                'ɲ'
            }
        }
        (AnbLanguage::Fulfulde, ShortcutKey::B) => {
            if shift {
                'Ɓ'
            } else {
                'ɓ'
            }
        }
        (AnbLanguage::Fulfulde, ShortcutKey::D) => {
            if shift {
                'Ɗ'
            } else {
                'ɗ'
            }
        }
        (AnbLanguage::Fulfulde, ShortcutKey::Y) => {
            if shift {
                'Ƴ'
            } else {
                'ƴ'
            }
        }
        (AnbLanguage::Moore | AnbLanguage::Dioula, ShortcutKey::Apostrophe) => CHAR_GLOTTAL,
        (AnbLanguage::Moore | AnbLanguage::Dioula, ShortcutKey::K) if matches!(preset, KeyboardPreset::Azerty) => CHAR_GLOTTAL,
        _ => return None,
    };

    Some(Action::InsertChar(ch))
}

/// Return the active letter shortcut hints for `language` and `preset`.
#[must_use]
pub fn letter_shortcut_hints(language: AnbLanguage, preset: KeyboardPreset) -> Vec<ShortcutHint> {
    let glottal_key = match preset {
        KeyboardPreset::Standard => "'",
        KeyboardPreset::Azerty => "k  or  '",
    };
    match language {
        AnbLanguage::Moore => vec![
            ShortcutHint { key_label: "e", output: "ɛ / Ɛ", description: "Open E" },
            ShortcutHint { key_label: "i", output: "ɩ / Ɩ", description: "Latin Iota" },
            ShortcutHint { key_label: "u", output: "ʋ / Ʋ", description: "Latin V with hook" },
            ShortcutHint { key_label: "n", output: "ŋ / Ŋ", description: "Eng" },
            ShortcutHint { key_label: glottal_key, output: "ʼ", description: "Glottal stop (U+02BC)" },
        ],
        AnbLanguage::Dioula => vec![
            ShortcutHint { key_label: "e", output: "ɛ / Ɛ", description: "Open E" },
            ShortcutHint { key_label: "o", output: "ɔ / Ɔ", description: "Open O" },
            ShortcutHint { key_label: "n", output: "ŋ / Ŋ", description: "Eng" },
            ShortcutHint { key_label: "g", output: "ɲ / Ɲ", description: "Palatal nasal" },
            ShortcutHint { key_label: glottal_key, output: "ʼ", description: "Glottal stop (U+02BC)" },
        ],
        AnbLanguage::Fulfulde => vec![
            ShortcutHint { key_label: "b", output: "ɓ / Ɓ", description: "Implosive B" },
            ShortcutHint { key_label: "d", output: "ɗ / Ɗ", description: "Implosive D" },
            ShortcutHint { key_label: "y", output: "ƴ / Ƴ", description: "Y with hook" },
            ShortcutHint { key_label: "n", output: "ŋ / Ŋ", description: "Eng" },
            ShortcutHint { key_label: "g", output: "ɲ / Ɲ", description: "Palatal nasal" },
        ],
        AnbLanguage::Off => Vec::new(),
    }
}

/// Shared diacritic shortcut hints across all active ANB languages.
pub const DIACRITIC_SHORTCUT_HINTS: [ShortcutHint; 4] = [
    ShortcutHint { key_label: "1", output: "`  (à)", description: "Low tone (U+0300)" },
    ShortcutHint { key_label: "2", output: "´  (á)", description: "High tone (U+0301)" },
    ShortcutHint { key_label: "3", output: "^  (â)", description: "Circumflex tone (U+0302)" },
    ShortcutHint { key_label: "4", output: "~  (ã)", description: "Nasalization (U+0303)" },
];

/// Long-press / popup alternatives for a base Latin letter (for touch or
/// on-screen keyboard UIs, matching E-Clavier's Android layout).
#[must_use]
pub fn long_press_alternatives(base: char) -> &'static [char] {
    match base.to_ascii_lowercase() {
        'e' => &['ɛ', 'é', 'è', 'ê', 'ë'],
        'i' => &['ɩ', 'î', 'ï'],
        'o' => &['ɔ', 'ô', 'ö'],
        'u' => &['ʋ', 'û', 'ù', 'ü'],
        'n' => &['ŋ', 'ɲ', 'ñ'],
        'd' => &['ɗ'],
        'b' => &['ɓ'],
        'y' => &['ƴ', 'ÿ'],
        'a' => &['à', 'â', 'ä'],
        'c' => &['ç'],
        _ => &[],
    }
}
