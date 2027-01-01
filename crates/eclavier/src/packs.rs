//! `craft-proof` Language Pack builder for ANB national languages (`mos`, `dyu`, `ff`).
//!
//! Generates spec-compliant Language Packs that `craft-proof` loads via
//! `craft_proof::packs::set_packs_dir(...)`:
//!
//! ```text
//! <packs_dir>/<locale>/pack.toml
//!                     /spelling.aff
//!                     /spelling.dic
//!                     /hyphenation.pat   (optional)
//!                     /LICENCES/LICENCE.txt
//! ```
//!
//! ## Production Lexicon Note
//!
//! This module generates the ANB-aware Hunspell affix rules (`SET UTF-8`,
//! `TRY`, `WORDCHARS`, `ICONV` glottal normalization, and `REP` rules mapping
//! plain ASCII approximations like `e` -> `ɛ` or `b` -> `ɓ` to ANB glyphs) and
//! packages any UTF-8 word list into a valid pack. For end-user spellchecking,
//! feed a full, verified lexicon (10,000+ words with an explicit SPDX licence)
//! rather than a small sample list.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::AnbLanguage;

/// Maximum number of unique words accepted when building a single `.dic` file
/// (bounded against hostile input).
pub const MAX_PACK_WORDS: usize = 500_000;

/// Maximum byte length of a single dictionary word entry.
pub const MAX_WORD_BYTES: usize = 128;

/// Input specification for generating a `craft-proof` Language Pack.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PackSpec {
    /// Target ANB language (must not be [`AnbLanguage::Off`]).
    pub language: AnbLanguage,
    /// SPDX licence expression recorded in `pack.toml` (e.g. `"MIT OR Apache-2.0"`).
    pub licence: String,
    /// Full licence / attribution text written to `LICENCES/LICENCE.txt`.
    pub licence_text: String,
    /// Dictionary words (one word per entry; deduplicated and sanitized on write).
    pub words: Vec<String>,
    /// Optional UTF-8 TeX/Liang hyphenation patterns written to `hyphenation.pat`.
    pub hyphenation_patterns: Option<String>,
}

impl PackSpec {
    /// Create a new pack specification for `language`.
    #[must_use]
    pub fn new(language: AnbLanguage, licence: impl Into<String>, licence_text: impl Into<String>, words: Vec<String>) -> Self {
        Self { language, licence: licence.into(), licence_text: licence_text.into(), words, hyphenation_patterns: None }
    }
}

/// Errors returned while validating or writing a `craft-proof` Language Pack.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PackError {
    /// [`AnbLanguage::Off`] has no BCP 47 locale and cannot produce a pack.
    InactiveLanguage,
    /// `licence` in [`PackSpec`] is empty.
    EmptyLicence,
    /// No valid words remained after sanitization.
    EmptyWordList,
    /// Filesystem I/O error while creating the pack directory or writing files.
    Io(String),
}

/// Parse a plain UTF-8 word list (one word per line; blank lines and `#`
/// comments are ignored).
#[must_use]
pub fn parse_word_list(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).map(ToOwned::to_owned).collect()
}

/// Render a `craft-proof`-compliant `pack.toml` manifest.
pub fn render_pack_toml(spec: &PackSpec) -> Result<String, PackError> {
    let locale = spec.language.bcp47_tag().ok_or(PackError::InactiveLanguage)?;
    let licence = sanitize_toml_str(&spec.licence);
    if licence.is_empty() {
        return Err(PackError::EmptyLicence);
    }
    let name = sanitize_toml_str(spec.language.display_name());
    Ok(format!("locale = \"{locale}\"\nname = \"{name}\"\nlicence = \"{licence}\"\n"))
}

/// Render an ANB-aware UTF-8 Hunspell `.aff` file for `language`.
///
/// Includes:
/// - `SET UTF-8`
/// - Language-specific `TRY` alphabet (including ANB extended Latin glyphs)
/// - `WORDCHARS` preserving the ANB glottal stop (`U+02BC`)
/// - `ICONV` normalizing straight apostrophe `'` to ANB glottal `ʼ` (Mooré/Dioula)
/// - `REP` replacement pairs so ASCII approximations (`e`, `i`, `u`, `o`, `n`,
///   `b`, `d`, `y`) suggest the right ANB letter (`ɛ`, `ɩ`, `ʋ`, `ɔ`, `ŋ`, `ɲ`,
///   `ɓ`, `ɗ`, `ƴ`).
pub fn render_spelling_aff(language: AnbLanguage) -> Result<String, PackError> {
    match language {
        AnbLanguage::Off => Err(PackError::InactiveLanguage),
        AnbLanguage::Moore => Ok(concat!(
            "SET UTF-8\n",
            "TRY aeɛiɩoɔuʋŋʼbdfghklmnprstvwyzAEƐIƖOƆUƲŊ\n",
            "WORDCHARS ʼ'\n",
            "\n",
            "ICONV 1\n",
            "ICONV ' ʼ\n",
            "\n",
            "MAP 4\n",
            "MAP eɛEƐ\n",
            "MAP iɩIƖ\n",
            "MAP uʋUƲ\n",
            "MAP nŋNŊ\n",
            "\n",
            "REP 8\n",
            "REP e ɛ\n",
            "REP i ɩ\n",
            "REP u ʋ\n",
            "REP n ŋ\n",
            "REP E Ɛ\n",
            "REP I Ɩ\n",
            "REP U Ʋ\n",
            "REP N Ŋ\n",
        )
        .to_string()),
        AnbLanguage::Dioula => Ok(concat!(
            "SET UTF-8\n",
            "TRY aeɛioɔuɲŋʼbcdfghjklmnprstvwyzAEƐIOƆUƝŊ\n",
            "WORDCHARS ʼ'\n",
            "\n",
            "ICONV 1\n",
            "ICONV ' ʼ\n",
            "\n",
            "MAP 3\n",
            "MAP eɛEƐ\n",
            "MAP oɔOƆ\n",
            "MAP nŋɲNŊƝ\n",
            "\n",
            "REP 8\n",
            "REP e ɛ\n",
            "REP o ɔ\n",
            "REP n ŋ\n",
            "REP ny ɲ\n",
            "REP E Ɛ\n",
            "REP O Ɔ\n",
            "REP N Ŋ\n",
            "REP Ny Ɲ\n",
        )
        .to_string()),
        AnbLanguage::Fulfulde => Ok(concat!(
            "SET UTF-8\n",
            "TRY aeiouɓɗƴŋɲbcdfghjklmnprstvwyzAEIOUƁƊƳŊƝ\n",
            "WORDCHARS ʼ'\n",
            "\n",
            "MAP 4\n",
            "MAP bɓBƁ\n",
            "MAP dɗDƊ\n",
            "MAP yƴYƳ\n",
            "MAP nŋɲNŊƝ\n",
            "\n",
            "REP 10\n",
            "REP b ɓ\n",
            "REP d ɗ\n",
            "REP y ƴ\n",
            "REP n ŋ\n",
            "REP ny ɲ\n",
            "REP B Ɓ\n",
            "REP D Ɗ\n",
            "REP Y Ƴ\n",
            "REP N Ŋ\n",
            "REP Ny Ɲ\n",
        )
        .to_string()),
    }
}

/// Render a deduplicated, sanitized UTF-8 Hunspell `.dic` file from `words`.
pub fn render_spelling_dic(words: &[String]) -> Result<String, PackError> {
    let mut unique = BTreeSet::new();
    for raw in words {
        let word = raw.trim();
        if word.is_empty() || word.len() > MAX_WORD_BYTES || word.chars().any(|c| c.is_control() || c.is_whitespace()) {
            continue;
        }
        unique.insert(word);
        if unique.len() >= MAX_PACK_WORDS {
            break;
        }
    }

    if unique.is_empty() {
        return Err(PackError::EmptyWordList);
    }

    let mut out = String::new();
    out.push_str(&unique.len().to_string());
    out.push('\n');
    for word in unique {
        out.push_str(word);
        out.push('\n');
    }
    Ok(out)
}

/// Write a complete `craft-proof` Language Pack under `<packs_root>/<locale>/`.
///
/// Returns the created pack directory path on success.
pub fn write_language_pack(packs_root: &Path, spec: &PackSpec) -> Result<PathBuf, PackError> {
    let locale = spec.language.bcp47_tag().ok_or(PackError::InactiveLanguage)?;
    let pack_toml = render_pack_toml(spec)?;
    let aff = render_spelling_aff(spec.language)?;
    let dic = render_spelling_dic(&spec.words)?;

    let pack_dir = packs_root.join(locale);
    let licences_dir = pack_dir.join("LICENCES");
    let map_io = |e: std::io::Error| PackError::Io(e.to_string());

    std::fs::create_dir_all(&licences_dir).map_err(map_io)?;
    std::fs::write(pack_dir.join("pack.toml"), pack_toml).map_err(map_io)?;
    std::fs::write(pack_dir.join("spelling.aff"), aff).map_err(map_io)?;
    std::fs::write(pack_dir.join("spelling.dic"), dic).map_err(map_io)?;

    let licence_body =
        if spec.licence_text.trim().is_empty() { format!("SPDX-License-Identifier: {}\n", spec.licence.trim()) } else { spec.licence_text.clone() };
    std::fs::write(licences_dir.join("LICENCE.txt"), licence_body).map_err(map_io)?;

    if let Some(patterns) = &spec.hyphenation_patterns {
        std::fs::write(pack_dir.join("hyphenation.pat"), patterns).map_err(map_io)?;
    }

    Ok(pack_dir)
}

fn sanitize_toml_str(input: &str) -> String {
    input.chars().filter(|&c| !c.is_control() && c != '"' && c != '\\').collect::<String>().trim().to_string()
}
