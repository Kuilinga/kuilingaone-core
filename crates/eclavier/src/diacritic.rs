//! ANB combining diacritic validation and grapheme-aware editing.
//!
//! Enforces the Alphabet National Burkinabè rules:
//! - Combining marks (`U+0300`, `U+0301`, `U+0302`, `U+0303`) attach only to
//!   the 18 ANB vowels (`a, e, ɛ, i, ɩ, o, ɔ, u, ʋ` and their uppercase forms).
//! - A single vowel may carry **at most one nasalization mark (`U+0303`)** and
//!   **at most one tone mark (`U+0300`, `U+0301`, or `U+0302`)**.
//! - Duplicate marks and marks on consonants or empty text are rejected.
//! - Backspace removes a base character together with all of its trailing
//!   combining marks in one step.

/// Official ANB glottal stop consonant (Modifier Letter Apostrophe, `U+02BC`).
pub const CHAR_GLOTTAL: char = '\u{02BC}';

/// Low tone (Combining Grave Accent, `U+0300`).
pub const TONE_LOW: char = '\u{0300}';

/// High tone (Combining Acute Accent, `U+0301`).
pub const TONE_HIGH: char = '\u{0301}';

/// Modulated / circumflex tone (Combining Circumflex Accent, `U+0302`).
pub const TONE_CIRC: char = '\u{0302}';

/// Nasalization (Combining Tilde, `U+0303`).
pub const TONE_NASAL: char = '\u{0303}';

/// The 18 ANB vowels eligible for tone and nasalization marks.
const ANB_VOWELS: [char; 18] = ['a', 'e', 'ɛ', 'i', 'ɩ', 'o', 'ɔ', 'u', 'ʋ', 'A', 'E', 'Ɛ', 'I', 'Ɩ', 'O', 'Ɔ', 'U', 'Ʋ'];

/// The 4 ANB combining diacritics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum Diacritic {
    /// Low tone (`U+0300`).
    LowTone,
    /// High tone (`U+0301`).
    HighTone,
    /// Circumflex / modulated tone (`U+0302`).
    CircumflexTone,
    /// Nasalization tilde (`U+0303`).
    Nasal,
}

impl Diacritic {
    /// All 4 ANB diacritics in toolbar display order.
    pub const ALL: &'static [Self] = &[Self::LowTone, Self::HighTone, Self::CircumflexTone, Self::Nasal];

    /// Unicode combining scalar value.
    #[must_use]
    pub const fn as_char(self) -> char {
        match self {
            Self::LowTone => TONE_LOW,
            Self::HighTone => TONE_HIGH,
            Self::CircumflexTone => TONE_CIRC,
            Self::Nasal => TONE_NASAL,
        }
    }

    /// Parse a Unicode combining mark into an ANB [`Diacritic`].
    #[must_use]
    pub const fn from_char(ch: char) -> Option<Self> {
        match ch {
            TONE_LOW => Some(Self::LowTone),
            TONE_HIGH => Some(Self::HighTone),
            TONE_CIRC => Some(Self::CircumflexTone),
            TONE_NASAL => Some(Self::Nasal),
            _ => None,
        }
    }

    /// Short display label for toolbar buttons (spacing accent glyphs present
    /// in every Latin font, avoiding `U+25CC` missing-glyph boxes).
    #[must_use]
    pub const fn button_label(self) -> &'static str {
        match self {
            Self::LowTone => "`",
            Self::HighTone => "´",
            Self::CircumflexTone => "^",
            Self::Nasal => "~",
        }
    }

    /// Accessible English description for screen readers / tooltips.
    #[must_use]
    pub const fn accessible_name(self) -> &'static str {
        match self {
            Self::LowTone => "Low tone",
            Self::HighTone => "High tone",
            Self::CircumflexTone => "Circumflex tone",
            Self::Nasal => "Nasalization",
        }
    }

    /// Whether this mark is a tone mark (as opposed to nasalization).
    #[must_use]
    pub const fn is_tone(self) -> bool {
        !matches!(self, Self::Nasal)
    }
}

/// Reason a combining diacritic was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DiacriticError {
    /// There is no character before the caret.
    EmptyPrecedingText,
    /// The base character before the caret is not an ANB vowel.
    NotAVowel,
    /// The vowel already carries this exact mark.
    DuplicateMark,
    /// The vowel already carries a tone mark (low, high, or circumflex).
    ToneAlreadyPresent,
    /// The buffer has reached its configured byte limit.
    BufferFull,
}

/// Returns `true` if `ch` is one of the 18 ANB vowels.
#[must_use]
pub fn is_anb_vowel(ch: char) -> bool {
    ANB_VOWELS.contains(&ch)
}

/// Returns `true` if `ch` lies in the Unicode Combining Diacritical Marks block
/// (`U+0300..=U+036F`).
#[must_use]
pub const fn is_combining_diacritic(ch: char) -> bool {
    matches!(ch as u32, 0x0300..=0x036F)
}

/// Inspect the trailing cluster of `preceding_text` and validate whether
/// `diacritic` may be appended to it.
pub fn validate_diacritic(preceding_text: &str, diacritic: Diacritic) -> Result<(), DiacriticError> {
    let mut has_nasal = false;
    let mut has_tone = false;
    let mut base: Option<char> = None;

    for ch in preceding_text.chars().rev() {
        if is_combining_diacritic(ch) {
            if let Some(existing) = Diacritic::from_char(ch) {
                if existing == diacritic {
                    return Err(DiacriticError::DuplicateMark);
                }
                if existing.is_tone() {
                    has_tone = true;
                } else {
                    has_nasal = true;
                }
            }
        } else {
            base = Some(ch);
            break;
        }
    }

    let Some(base_char) = base else {
        return Err(DiacriticError::EmptyPrecedingText);
    };
    if !is_anb_vowel(base_char) {
        return Err(DiacriticError::NotAVowel);
    }
    if diacritic.is_tone() && has_tone {
        return Err(DiacriticError::ToneAlreadyPresent);
    }
    if !diacritic.is_tone() && has_nasal {
        return Err(DiacriticError::DuplicateMark);
    }
    Ok(())
}

/// Convenience boolean check for whether `diacritic` can be applied to the end
/// of `preceding_text`.
#[must_use]
pub fn can_apply_diacritic(preceding_text: &str, diacritic: Diacritic) -> bool {
    validate_diacritic(preceding_text, diacritic).is_ok()
}

/// Append `diacritic` to `target` if the preceding vowel accepts it.
pub fn apply_diacritic_to_str(target: &mut String, diacritic: Diacritic) -> Result<(), DiacriticError> {
    validate_diacritic(target, diacritic)?;
    target.push(diacritic.as_char());
    Ok(())
}

/// Remove a single trailing combining diacritic if present, or otherwise remove
/// the last character (`ɛ̃́` → `ɛ̃` → `ɛ` → empty). Returns `true` if `target` was
/// modified.
pub fn backspace_diacritic_or_char(target: &mut String) -> bool {
    target.pop().is_some()
}

/// Remove the last base character together with all of its trailing combining
/// diacritical marks (`U+0300..=U+036F`). Returns `true` if `target` was modified.
pub fn backspace_grapheme(target: &mut String) -> bool {
    let mut removed = false;
    while let Some(ch) = target.chars().next_back() {
        target.pop();
        removed = true;
        if !is_combining_diacritic(ch) {
            break;
        }
    }
    removed
}
