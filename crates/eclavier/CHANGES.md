# craft-eclavier: change summary and quality audit

## What we built

We added a new shared crate at `crates/eclavier` (`craft-eclavier`) so any Craft app in `kuilingaone-core` (WordCraft, PdfCraft, DeckCraft, and others) can support typing and spellchecking in Mooré (`mos`), Dioula (`dyu`), and Fulfulde (`ff`) using the Alphabet National Burkinabe (ANB).

The crate replaces the MATLAB-generated C prototype (`cpp_version/`) and Android IME logic (`android_version/`) with a clean-room Rust library that compiles with `unsafe_code = "forbid"` and zero external dependencies in its default build.

### Files added

- `crates/eclavier/Cargo.toml`: Crate manifest inheriting workspace edition 2024, version, licence, and clippy lints, with optional `serde` and `ui` (`egui`) features.
- `crates/eclavier/src/lib.rs`: `AnbLanguage` (`Off`, `Moore`, `Dioula`, `Fulfulde`), `TriggerMode` (`AltGrOnly` default vs `AltOrAltGr`), `EClavierConfig`, `Action`, and `EClavierEngine`.
- `crates/eclavier/src/keymap.rs`: Physical keyboard shortcut mappings (`e` -> `ɛ`, `i` -> `ɩ`, `u` -> `ʋ`, `o` -> `ɔ`, `n` -> `ŋ`, `g` -> `ɲ`, `b` -> `ɓ`, `d` -> `ɗ`, `y` -> `ƴ`, `'` -> `ʼ`, `1..4` -> low/high/circumflex/nasal marks), Shift uppercase handling, the 5 dynamic ANB keys per language, and long-press alternatives.
- `crates/eclavier/src/diacritic.rs`: Combining-mark validator and grapheme-aware backspace (`backspace_grapheme`).
- `crates/eclavier/src/packs.rs`: `craft-proof` Language Pack builder generating `pack.toml`, ANB-aware Hunspell `spelling.aff` (`SET UTF-8`, `TRY`, `WORDCHARS`, `ICONV`, `MAP`, `REP`), deduplicated `spelling.dic`, and `LICENCES/LICENCE.txt`.
- `crates/eclavier/src/tts.rs`: Zero-dependency `SpeechSynthesizer` trait and `UnavailableSynthesizer` placeholder for future national-language TTS contributors.
- `crates/eclavier/src/ui.rs`: Optional `egui` toolbar (`EClavierBar`) and key-event reader (`collect_key_actions`).
- `crates/eclavier/tests/it/main.rs`: Six integration tests covering language tags, shortcut modes, diacritic stacking, buffer bounds, TTS placeholder behavior, and end-to-end `craft-proof` pack loading and suggestion checks.

### Bugs fixed during the port from C and Android

1. **Stacked diacritics on Android:** `AnbEngine.kt` checked only the single character before the caret, so users could not place both a nasal tilde (`U+0303`) and a tone mark (`U+0301`) on the same vowel. `diacritic::validate_diacritic` scans back through trailing combining marks to the base vowel and allows at most one nasal mark plus one tone mark.
2. **Unbounded alternating diacritics in C:** `engine_insert_char.c` only blocked identical consecutive marks, allowing alternating tones (`\u0300\u0301\u0300\u0301`) to stack forever. The Rust validator rejects any second tone mark with `DiacriticError::ToneAlreadyPresent`.
3. **Missing 5th ANB key in C:** `engine_get_active_keys.c` left slot 5 empty (`0`) for Mooré and Dioula. `keymap::active_special_keys` aligns with `AnbEngine.kt` (`ŋ` in Mooré, `ʼ` in Dioula).
4. **Desktop menu collisions:** Plain `Alt+<key>` triggers Windows and Linux menu mnemonics (`Alt+F`, `Alt+E`). `TriggerMode::AltGrOnly` is the default, with `AltOrAltGr` available as an explicit opt-in.
5. **Multi-character ASCII suggestions in `craft-proof`:** Initial `REP` rules only handled single-character edits (`wusgo` -> `wʋsgo`), missing words with two ASCII approximations (`sogoma` -> `sɔgɔma`). Adding Hunspell `MAP` equivalence groups fixed multi-character suggestions across all three languages.

---

## Ponytail quality audit (`crates/eclavier`)

What this repo does: `craft-eclavier` translates physical keyboard shortcuts and toolbar clicks into Alphabet National Burkinabe characters and diacritics for Mooré, Dioula, and Fulfulde, and writes Hunspell language packs for `craft-proof`. Assumed load: one desktop user typing in a Craft app (WordCraft, PdfCraft, DeckCraft) at 60 FPS, plus occasional single-process CLI or app calls to write a language pack of up to 500,000 words.

### Must fix (Resolved)

1. ~~**`collect_key_actions` does not consume matched `egui` key events**~~ — **Fixed** in `crates/eclavier/src/ui.rs`: switched to `ctx.input_mut` and `input.events.retain(...)`, stripping matched `Event::Key` events and any immediately following OS-emitted companion `Event::Text` while preserving unrelated key/text events in the same frame.

2. ~~**`AltGr` detection fails on Linux and macOS**~~ — **Fixed** in `crates/eclavier/src/ui.rs`: `egui_modifiers_to_eclavier_for_platform` uses `alt && ctrl && !mac_cmd` on Windows and `alt && !ctrl && !mac_cmd` on Linux/macOS/web so `TriggerMode::AltGrOnly` works on non-Windows platforms without firing on `Ctrl+Alt` or `Cmd+Alt`.

### Should fix

3. **`write_language_pack` writes files in place without staging** (`crates/eclavier/src/packs.rs:L209-234`)
   - **What this is:** Creates `<packs_root>/<locale>/` and writes `pack.toml`, `spelling.aff`, `spelling.dic`, `LICENCES/LICENCE.txt`, and optionally `hyphenation.pat`.
   - **Problem:** Files are written directly into the target folder one by one. If `spelling.dic` fails (disk full or interrupted process), a half-written pack remains on disk; if an older pack had `hyphenation.pat` and the new `PackSpec` has `hyphenation_patterns: None`, the stale file stays behind.
   - **Fix:** Write into a temporary sibling directory (`.tmp-<locale>`) and rename into place, or remove any stale `hyphenation.pat` when `hyphenation_patterns` is `None`.
   - **If we skip it:** Interrupted pack builds leave broken packs that fail `craft_proof::packs::load_errors()`, and stale hyphenation patterns linger across rebuilds.

4. ~~**`ui.rs` has no automated tests**~~ — **Fixed** in `crates/eclavier/tests/it/main.rs` (`ui_collect_key_actions_consumes_matched_key_and_companion_text` using `egui::Context` + `egui::RawInput`) and `crates/eclavier/src/ui.rs` (`platform_altgr_semantics_work_on_windows_and_unix`).

5. **Internal scratch buffer in `EClavierEngine` duplicates host editor state** (`crates/eclavier/src/lib.rs:L160-270`)
   - **What this is:** `EClavierEngine` holds a `buffer: String` along with `text`, `clear`, `push_char`, `push_diacritic`, `backspace`, `apply_action`, and `max_buffer_bytes`.
   - **Problem:** Craft apps (WordCraft, PdfCraft, DeckCraft) own their own document buffers and only need `translate_keystroke` plus the stateless `diacritic::apply_diacritic_to_str` and `backspace_grapheme` helpers. Carrying a private `String` inside the engine adds 60 lines of API that no desktop editor will call.
   - **Fix:** If no standalone CLI or test harness needs an internal buffer, drop `buffer` and `max_buffer_bytes` from `EClavierEngine` and keep `EClavierEngine` as pure keyboard state (language, trigger mode, shift).
   - **If we skip it:** Small maintenance cost (about 60 lines to keep tested and documented), no runtime harm.

### Nice to have

6. **`AnbLanguage::from_tag` allocates on every call** (`crates/eclavier/src/lib.rs:L85-94`)
   - **What this is:** Parses a BCP 47 tag or language name into `Option<AnbLanguage>`.
   - **Problem:** `tag.trim().to_ascii_lowercase()` allocates a `String` even for short ASCII tags like `"mos"`, `"dyu"`, or `"ff"`.
   - **Fix:** Match ASCII tags with `eq_ignore_ascii_case` first, only falling back to lowercase allocation for accented names like `"Mooré"` and `"Fulfuldé"`.
   - **If we skip it:** Negligible cost unless called in a hot loop.

Verdict: Core typing, diacritic rules, and `craft-proof` pack generation are healthy and tested; fix findings 1 and 2 in `ui.rs` before wiring `craft-eclavier` into WordCraft, PdfCraft, or DeckCraft.
Lean: -60 lines, -0 dependencies possible (if the scratch buffer in `EClavierEngine` is dropped).
Not checked: Live interactive `egui` rendering in WordCraft/PdfCraft/DeckCraft, Snyk SAST scan (`snyk_auth` not authenticated), and `wasm32-unknown-unknown` target build (`wasm32` target not tested in this session).
