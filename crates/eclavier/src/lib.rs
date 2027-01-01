//! # craft-eclavier
//!
//! Clean-room Rust engine for **E-Clavier**, an input method for the
//! **Alphabet National Burkinabè (ANB)** supporting Mooré (`mos`), Dioula (`dyu`),
//! and Fulfulde (`ff`), designed to be extensible to additional national languages.
//!
//! ## Scope
//!
//! - **Core engine (default features, zero external dependencies, `wasm32`-safe):**
//!   - Language selection ([`AnbLanguage`]) and per-language ANB character sets
//!   - Physical keyboard shortcut mapping (`AltGr` / `Alt` + key) for special
//!     characters and combining diacritics ([`keymap`])
//!   - Linguistically validated diacritic composition (at most one nasalization
//!     mark and one tone mark per ANB vowel; consonants rejected) and
//!     grapheme-aware backspace ([`diacritic`])
//!   - Zero-dependency [`tts`] extension trait for future Mooré / Dioula /
//!     Fulfulde speech synthesis contributors
//! - **Optional `ui` feature (`egui`):**
//!   - [`ui::EClavierBar`] compact toolbar (language picker, 5 dynamic ANB keys,
//!     4 tone/nasal buttons) and key-event interceptor for WordCraft, PdfCraft,
//!     DeckCraft, and other Craft apps.
//! - **Optional `serde` feature:**
//!   - Serialization for [`AnbLanguage`], [`TriggerMode`], and [`EClavierConfig`].

pub mod diacritic;
pub mod keymap;
pub mod packs;
pub mod tts;

#[cfg(feature = "ui")]
pub mod ui;

pub use diacritic::{
    CHAR_GLOTTAL, Diacritic, DiacriticError, TONE_CIRC, TONE_HIGH, TONE_LOW, TONE_NASAL, apply_diacritic_to_str, backspace_diacritic_or_char,
    backspace_grapheme, can_apply_diacritic, is_anb_vowel, is_combining_diacritic,
};
pub use keymap::{
    DIACRITIC_SHORTCUT_HINTS, KeyStroke, KeyboardPreset, Modifiers, ShortcutHint, ShortcutKey, active_special_keys, letter_shortcut_hints,
    long_press_alternatives, map_shortcut, map_shortcut_with_preset,
};

/// National languages supported by E-Clavier.
///
/// Marked `#[non_exhaustive]` so additional national languages (up to the 15
/// target Burkina Faso languages and beyond) can be added without breaking
/// downstream callers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum AnbLanguage {
    /// E-Clavier interception is disabled; keys pass through untouched.
    #[default]
    Off,
    /// Mooré (`mos`).
    Moore,
    /// Dioula / Jula (`dyu`).
    Dioula,
    /// Fulfulde / Pulaar (`ff`).
    Fulfulde,
}

impl AnbLanguage {
    /// All active (non-`Off`) languages in display order.
    pub const ALL_ACTIVE: &'static [Self] = &[Self::Moore, Self::Dioula, Self::Fulfulde];

    /// BCP 47 language tag, or `None` when [`AnbLanguage::Off`].
    #[must_use]
    pub const fn bcp47_tag(self) -> Option<&'static str> {
        match self {
            Self::Off => None,
            Self::Moore => Some("mos"),
            Self::Dioula => Some("dyu"),
            Self::Fulfulde => Some("ff"),
        }
    }

    /// Human-readable display label for menus and toolbars.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Moore => "Mooré",
            Self::Dioula => "Dioula",
            Self::Fulfulde => "Fulfuldé",
        }
    }

    /// Parse a BCP 47 tag or language name (case-insensitive).
    #[must_use]
    pub fn from_tag(tag: &str) -> Option<Self> {
        let normalized = tag.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "off" | "none" => Some(Self::Off),
            "mos" | "moore" | "mooré" => Some(Self::Moore),
            "dyu" | "dioula" | "jula" => Some(Self::Dioula),
            "ff" | "ful" | "fuv" | "fulfulde" | "fulfuldé" | "pulaar" => Some(Self::Fulfulde),
            _ => None,
        }
    }

    /// Whether an active ANB language is selected.
    #[must_use]
    pub const fn is_active(self) -> bool {
        !matches!(self, Self::Off)
    }
}

/// Which modifier activates physical-keyboard ANB shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum TriggerMode {
    /// Only Right Alt (`AltGr` / `Ctrl+Alt` on Windows) triggers shortcuts.
    /// Avoids colliding with desktop menu mnemonics (`Alt+F`, `Alt+E`, etc.).
    #[default]
    AltGrOnly,
    /// Either `Alt` or `AltGr` triggers shortcuts whenever a language is active.
    AltOrAltGr,
}

/// Configuration for [`EClavierEngine`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct EClavierConfig {
    /// Active national language (`Off` by default).
    pub language: AnbLanguage,
    /// Modifier key policy for physical keyboard shortcuts.
    pub trigger_mode: TriggerMode,
    /// Physical keyboard layout preset (`Standard` or `Azerty`).
    pub keyboard_preset: KeyboardPreset,
    /// Maximum UTF-8 byte length for the internal scratch buffer (bounded
    /// against hostile input).
    pub max_buffer_bytes: usize,
}

impl Default for EClavierConfig {
    fn default() -> Self {
        Self {
            language: AnbLanguage::Off,
            trigger_mode: TriggerMode::AltGrOnly,
            keyboard_preset: KeyboardPreset::Standard,
            max_buffer_bytes: 16 * 1024,
        }
    }
}

/// Action produced by E-Clavier for the host text editor to apply at the caret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Action {
    /// Insert a literal ANB character (e.g., `ɛ`, `ŋ`, `ɓ`, `ʼ`).
    InsertChar(char),
    /// Apply a combining diacritic (`̀`, `́`, `̂`, `̃`) to the vowel before the caret.
    /// The host should validate with [`can_apply_diacritic`] / [`apply_diacritic_to_str`].
    InsertDiacritic(Diacritic),
    /// Delete one trailing combining diacritic if present, otherwise one base
    /// character (`ɛ̃́` → `ɛ̃` → `ɛ` → empty).
    BackspaceMark,
    /// Delete one base character together with all its trailing combining marks.
    BackspaceGrapheme,
}

/// Stateful E-Clavier engine that maps physical keystrokes to ANB actions and
/// optionally maintains a bounded text buffer for standalone / headless use.
#[derive(Debug, Clone)]
pub struct EClavierEngine {
    config: EClavierConfig,
    shift_active: bool,
    buffer: String,
}

impl Default for EClavierEngine {
    fn default() -> Self {
        Self::new(EClavierConfig::default())
    }
}

impl EClavierEngine {
    /// Create a new engine with the given configuration.
    #[must_use]
    pub fn new(config: EClavierConfig) -> Self {
        Self { config, shift_active: false, buffer: String::new() }
    }

    /// Current configuration.
    #[must_use]
    pub const fn config(&self) -> EClavierConfig {
        self.config
    }

    /// Active language.
    #[must_use]
    pub const fn language(&self) -> AnbLanguage {
        self.config.language
    }

    /// Switch the active language.
    pub fn set_language(&mut self, language: AnbLanguage) {
        self.config.language = language;
    }

    /// Switch the physical shortcut trigger mode.
    pub fn set_trigger_mode(&mut self, trigger_mode: TriggerMode) {
        self.config.trigger_mode = trigger_mode;
    }

    /// Active physical keyboard preset.
    #[must_use]
    pub const fn keyboard_preset(&self) -> KeyboardPreset {
        self.config.keyboard_preset
    }

    /// Switch the physical keyboard preset (`Standard` or `Azerty`).
    pub fn set_keyboard_preset(&mut self, preset: KeyboardPreset) {
        self.config.keyboard_preset = preset;
    }

    /// Current on-screen Shift state (for virtual toolbar buttons).
    #[must_use]
    pub const fn is_shift(&self) -> bool {
        self.shift_active
    }

    /// Set on-screen Shift state.
    pub fn set_shift(&mut self, shift: bool) {
        self.shift_active = shift;
    }

    /// The 5 dynamic ANB special keys for the active language and current Shift state.
    #[must_use]
    pub fn active_special_keys(&self) -> Option<[char; 5]> {
        active_special_keys(self.config.language, self.shift_active)
    }

    /// Translate a physical keystroke into an [`Action`] according to the active
    /// language, [`TriggerMode`], and [`KeyboardPreset`]. Returns `None` if the
    /// keystroke should pass through to the host application untouched.
    #[must_use]
    pub fn translate_keystroke(&self, stroke: KeyStroke) -> Option<Action> {
        map_shortcut_with_preset(self.config.language, self.config.trigger_mode, self.config.keyboard_preset, stroke)
    }

    /// Read-only view of the internal scratch buffer.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.buffer
    }

    /// Clear the internal scratch buffer.
    pub fn clear(&mut self) {
        self.buffer.clear();
    }

    /// Insert a plain character into the internal scratch buffer, respecting
    /// `max_buffer_bytes`. Returns `true` if inserted.
    pub fn push_char(&mut self, ch: char) -> bool {
        if ch == '\0' {
            return false;
        }
        if let Some(diacritic) = Diacritic::from_char(ch) {
            return self.push_diacritic(diacritic).is_ok();
        }
        if self.buffer.len().saturating_add(ch.len_utf8()) > self.config.max_buffer_bytes {
            return false;
        }
        self.buffer.push(ch);
        true
    }

    /// Apply a combining diacritic to the vowel at the end of the internal
    /// scratch buffer.
    pub fn push_diacritic(&mut self, diacritic: Diacritic) -> Result<(), DiacriticError> {
        let mark = diacritic.as_char();
        if self.buffer.len().saturating_add(mark.len_utf8()) > self.config.max_buffer_bytes {
            return Err(DiacriticError::BufferFull);
        }
        apply_diacritic_to_str(&mut self.buffer, diacritic)
    }

    /// Delete one trailing combining diacritic if present, otherwise one base
    /// character from the internal scratch buffer.
    pub fn backspace_mark(&mut self) -> bool {
        backspace_diacritic_or_char(&mut self.buffer)
    }

    /// Delete the last base character and all its trailing combining marks from
    /// the internal scratch buffer. Returns `true` if anything was removed.
    pub fn backspace(&mut self) -> bool {
        backspace_grapheme(&mut self.buffer)
    }

    /// Apply an [`Action`] directly to the internal scratch buffer.
    pub fn apply_action(&mut self, action: Action) -> bool {
        match action {
            Action::InsertChar(ch) => self.push_char(ch),
            Action::InsertDiacritic(d) => self.push_diacritic(d).is_ok(),
            Action::BackspaceMark => self.backspace_mark(),
            Action::BackspaceGrapheme => self.backspace(),
        }
    }
}
