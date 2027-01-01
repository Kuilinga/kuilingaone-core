# craft-eclavier

`craft-eclavier` is a Rust input-method engine and optional `egui` toolbar for typing Burkina Faso national languages in the Alphabet National Burkinabe (ANB). Any Craft app built on this workspace (WordCraft, PdfCraft, DeckCraft, and others) can embed it to let users write Mooré (`mos`), Dioula (`dyu`), and Fulfulde (`ff`) without installing an OS-level keyboard layout.

The default build has zero external dependencies, forbids `unsafe`, does not panic on bad input, and builds for `wasm32`. Enums are marked `#[non_exhaustive]` so the remaining 12 Burkina Faso national languages can be added without breaking callers.

## Physical keyboard shortcuts

Pick a language (`Mooré`, `Dioula`, or `Fulfuldé`), then hold `AltGr` (the default, chosen to avoid colliding with desktop menu shortcuts like `Alt+F` or `Alt+E`) or `Alt` when `TriggerMode::AltOrAltGr` is enabled. Hold `Shift` for uppercase letters.

| Key | Mooré (`mos`) | Dioula (`dyu`) | Fulfulde (`ff`) |
| --- | --- | --- | --- |
| `e` | `ɛ` / `Ɛ` | `ɛ` / `Ɛ` | none |
| `i` | `ɩ` / `Ɩ` | none | none |
| `u` | `ʋ` / `Ʋ` | none | none |
| `o` | none | `ɔ` / `Ɔ` | none |
| `n` | `ŋ` / `Ŋ` | `ŋ` / `Ŋ` | `ŋ` / `Ŋ` |
| `g` | none | `ɲ` / `Ɲ` | `ɲ` / `Ɲ` |
| `b` | none | none | `ɓ` / `Ɓ` |
| `d` | none | none | `ɗ` / `Ɗ` |
| `y` | none | none | `ƴ` / `Ƴ` |
| `'` | `ʼ` (U+02BC) | `ʼ` (U+02BC) | none |
| `1` | `◌̀` (low tone, U+0300) | `◌̀` | `◌̀` |
| `2` | `◌́` (high tone, U+0301) | `◌́` | `◌́` |
| `3` | `◌̂` (circumflex tone, U+0302) | `◌̂` | `◌̂` |
| `4` | `◌̃` (nasalization, U+0303) | `◌̃` | `◌̃` |

## Diacritic rules

Combining marks only attach to the 18 ANB vowels (`a, e, ɛ, i, ɩ, o, ɔ, u, ʋ` and their uppercase forms). Each vowel accepts at most one nasalization mark (`U+0303`) and one tone mark (`U+0300`, `U+0301`, or `U+0302`), so stacked forms like `ɛ̃́` work while consonants and duplicate marks are rejected. `backspace_grapheme` removes a base character and all of its trailing combining marks in one step.

## Usage

```rust
use craft_eclavier::{
    Action, AnbLanguage, Diacritic, EClavierConfig, EClavierEngine, KeyStroke, Modifiers,
    ShortcutKey, TriggerMode,
};

let mut config = EClavierConfig::default();
config.language = AnbLanguage::Moore;
config.trigger_mode = TriggerMode::AltOrAltGr;
let mut engine = EClavierEngine::new(config);

let stroke = KeyStroke {
    key: ShortcutKey::E,
    modifiers: Modifiers { alt: true, ..Modifiers::default() },
};
assert_eq!(engine.translate_keystroke(stroke), Some(Action::InsertChar('ɛ')));

engine.push_char('ɛ');
assert!(engine.push_diacritic(Diacritic::Nasal).is_ok());
assert!(engine.push_diacritic(Diacritic::HighTone).is_ok());
assert_eq!(engine.text(), "ɛ\u{0303}\u{0301}");
```

Enable the `ui` feature to use `craft_eclavier::ui::EClavierBar` (language switcher, 5 ANB keys, 4 diacritic buttons, trigger toggle) and `craft_eclavier::ui::collect_key_actions` in an `egui` app. Enable the `serde` feature to serialize `AnbLanguage`, `TriggerMode`, and `EClavierConfig`.

## Building `craft-proof` language packs

`craft-proof` already supports `mos`, `dyu`, and `ff` through `ProofLang::Pack(...)`. `craft_eclavier::packs::write_language_pack` writes a complete pack folder (`pack.toml`, `spelling.aff`, `spelling.dic`, `LICENCES/LICENCE.txt`, and an optional `hyphenation.pat`) from any UTF-8 word list.

```rust
use std::path::Path;
use craft_eclavier::AnbLanguage;
use craft_eclavier::packs::{PackSpec, parse_word_list, write_language_pack};

let words = parse_word_list("kibare\nlaafi\nwʋsgo\nbɛɛ\n");
let spec = PackSpec::new(AnbLanguage::Moore, "MIT OR Apache-2.0", "Lexicon licence text", words);
write_language_pack(Path::new("/path/to/language-packs"), &spec)?;
```

The generated `spelling.aff` sets `SET UTF-8`, language-specific `TRY` alphabets, `WORDCHARS` for the ANB glottal stop `ʼ`, `ICONV` to normalize straight `'` to `ʼ`, and `MAP` plus `REP` tables so ASCII approximations like `wusgo`, `sogoma`, or `yamde` suggest `wʋsgo`, `sɔgɔma`, and `ƴamde`.

Do not ship a small sample word list to end users. A spellchecker with 50 words marks almost every real sentence as wrong. Feed a verified, open-licensed lexicon of at least 10,000 words per language into `write_language_pack`, then point `craft_proof::packs::set_packs_dir` at the folder.

## State of open-source Burkinabe spelling data

No official Hunspell `.aff` suggestion rules for Mooré, Dioula, or Fulfulde have been published upstream by Burkinabe researchers on GitHub, LibreOffice, or Hugging Face yet. The rules in `crates/eclavier/src/packs.rs` are a starting point that contributors can extend with morphological `PFX` and `SFX` rules.

Several open text and speech corpora maintained by Burkinabe researchers and communities exist and can help build word lists or future voice models, provided you verify each dataset's licence before redistributing anything:

- `burkimbia/moore-parallel-corpus` on Hugging Face (BurkimbIA community, includes Mooré lexical glosses and parallel text).
- `aikinggroup/delia-corpus-text` on Hugging Face (`lexicon-mos`, `sentences-dyu`, and `sentences-ful` layers).
- `sawallesalfo/MooreFRCollections` on GitHub (Mooré and French bilingual text collections).
- `mooredataset/baoore-dataset-1` on Hugging Face (French and Mooré parallel text and lexical entries).
- `anyantudre/FasoSpeechCorpora` on GitHub (MIT-licensed audio and text toolkit for Mooré, Dioula, and Fulfulde).
- SIL Keyman `sil_moore.kmp` (open-source Mooré keyboard layout on French AZERTY, useful if you add an AZERTY preset).

## Future objective: national-language TTS

`craft-eclavier` v1 handles typing and writing only, with no machine-learning dependencies. Adding offline text-to-speech for Mooré, Dioula, and Fulfulde in WordCraft, PdfCraft, and DeckCraft is an open project goal. The `craft_eclavier::tts::SpeechSynthesizer` trait defines the audio contract so a contributor with an open-licensed voice model can plug it in without changing the typing code.

See [CONTRIBUTING.md](CONTRIBUTING.md) for step-by-step instructions on adding a TTS backend or a corpus language pack, including copyright rules. See [CHANGES.md](CHANGES.md) for a summary of what was built and a full code audit.

## Checks

```sh
cargo fmt -p craft-eclavier --check
cargo clippy -p craft-eclavier --all-targets --all-features -- -D warnings
cargo test -p craft-eclavier --all-features
```
