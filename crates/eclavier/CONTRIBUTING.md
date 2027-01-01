# Contributing to craft-eclavier

This guide explains how to extend `craft-eclavier` in two areas: plugging in a text-to-speech (TTS) model for Burkina Faso national languages, and building a real `craft-proof` spellchecking language pack for Mooré (`mos`), Dioula (`dyu`), or Fulfulde (`ff`).

All code in this crate must follow the workspace rules in [AGENTS.md](../../AGENTS.md): Rust edition 2024, `unsafe_code = "forbid"`, no panics on untrusted input, and clean `cargo fmt`, `cargo clippy -- -D warnings`, and `cargo test` runs.

## 1. Implementing a national-language TTS backend

`craft-eclavier` keeps its default build free of machine-learning dependencies so the typing engine stays small and compiles to `wasm32`. Any TTS backend must live behind an optional Cargo feature.

### Step 1: Add an optional Cargo feature

In `crates/eclavier/Cargo.toml`, add a non-default feature for your runtime (for example, `tts-candle` or `tts-onnx`) and mark its dependencies `optional = true`. Do not add ML crates to default dependencies. Verify that `cargo check -p craft-eclavier` still builds with zero external crates.

### Step 2: Implement `SpeechSynthesizer`

Create a module gated with `#[cfg(feature = "tts-...")]` and implement `craft_eclavier::tts::SpeechSynthesizer`:

```rust
use craft_eclavier::AnbLanguage;
use craft_eclavier::tts::{
    SpeechSynthesizer, SynthesisError, SynthesisRequest, SynthesizedAudio,
};

pub struct MyAnbSynthesizer {
    // Loaded model weights and tokenizer
}

impl SpeechSynthesizer for MyAnbSynthesizer {
    fn supported_languages(&self) -> &[AnbLanguage] {
        &[AnbLanguage::Moore]
    }

    fn synthesize(
        &self,
        request: &SynthesisRequest<'_>,
    ) -> Result<SynthesizedAudio, SynthesisError> {
        if !self.supported_languages().contains(&request.language) {
            return Err(SynthesisError::UnsupportedLanguage(request.language));
        }
        let text = request.text.trim();
        if text.is_empty() || text.len() > 8_192 {
            return Err(SynthesisError::InvalidInput);
        }

        // Run inference and return mono f32 PCM samples clamped to -1.0..=1.0.
        let samples = Vec::new();
        Ok(SynthesizedAudio {
            sample_rate_hz: 22_050,
            samples,
        })
    }
}
```

Check every input bound before allocating buffers. Reject `AnbLanguage::Off`, empty text, NaN or non-positive speaking rates, and overly long strings with `SynthesisError::InvalidInput`. Clamp output samples to `-1.0..=1.0` so a bad model output cannot produce NaN audio.

### Step 3: Pin weights and gate downloads behind consent

Never commit binary model weights to Git. Follow the pattern already used in `crates/asr`: define a manifest with the exact repository, revision, byte size, SHA-256 digest, and SPDX licence for every file, and require explicit user consent before downloading anything over HTTPS. Verify file size and SHA-256 before loading weights.

### Step 4: Test without network access

Add tests in `crates/eclavier/tests/it/main.rs` that cover invalid input, unsupported languages, and manifest verification using local fixtures or fake transports. Keep tests that require downloaded weights behind `#[ignore]` with clear instructions for running them manually.

---

## 2. Building a `craft-proof` corpus language pack

`craft-proof` loads external language packs from `<packs_dir>/<locale>/` at runtime. You do not need to modify `craft-proof` to add spellchecking for `mos`, `dyu`, or `ff`.

### Step 1: Collect and clean a UTF-8 word list

Prepare a plain UTF-8 text file (`words.txt`) with one word per line. Lines starting with `#` are ignored by `parse_word_list`.

Before turning a raw text corpus into a dictionary, clean it carefully:

1. Normalize Unicode consistently (NFC or the exact combining form your lexicon uses) and reject words containing stray digits, URLs, or non-ANB symbols.
2. Filter by frequency. Words that appear only once in a scraped corpus are often typos or French loanwords; start with a threshold of at least 5 occurrences across distinct sentences.
3. Have a native speaker review at least the top 500 entries and verify ANB characters (`ɛ, ɩ, ʋ, ɔ, ŋ, ɲ, ɓ, ɗ, ƴ, ʼ`) and nasalization marks.

### Step 2: Generate the pack folder

Call `craft_eclavier::packs::write_language_pack` from a small script or Rust binary:

```rust
use std::path::Path;
use craft_eclavier::AnbLanguage;
use craft_eclavier::packs::{PackSpec, parse_word_list, write_language_pack};

fn build_moore_pack(words_txt: &str, out_dir: &Path) -> Result<(), craft_eclavier::packs::PackError> {
    let words = parse_word_list(words_txt);
    let spec = PackSpec::new(
        AnbLanguage::Moore,
        "CC-BY-4.0",
        "Mooré lexicon by <Author/Org>, licensed under CC-BY-4.0.\nSource: <URL>\n",
        words,
    );
    write_language_pack(out_dir, &spec)?;
    Ok(())
}
```

This creates `<out_dir>/mos/` containing `pack.toml`, `spelling.aff`, `spelling.dic`, and `LICENCES/LICENCE.txt`.

### Step 3: Verify with `craft-proof`

Point `craft-proof` at `<out_dir>` and confirm zero load errors, zero false positives on known ANB text, and useful suggestions on common typos:

```rust
craft_proof::packs::set_packs_dir(Some(out_dir.to_path_buf()));
assert!(craft_proof::packs::load_errors().is_empty());

let mos = craft_proof::ProofLang::from_tag(AnbLanguage::Moore.bcp47_tag());
assert!(mos.is_proofed());
```

To test inside WordCraft or another Craft app, copy the generated `mos`, `dyu`, or `ff` folder into the app's language-packs directory (`<font-store>/language-packs/`) or set `WORDCRAFT_DICTIONARIES` to the folder holding `spelling.aff` and `spelling.dic`.

### Step 4: Improve morphological rules (optional)

`render_spelling_aff` in `crates/eclavier/src/packs.rs` currently writes `TRY`, `WORDCHARS`, `ICONV`, `MAP`, and `REP` rules. Linguists who want smaller dictionaries and better coverage can add Hunspell `SFX` and `PFX` rules for Mooré noun-class plurals and verb inflections, Dioula compounds, or Fulfulde consonant mutations. Keep every rule tested in `crates/eclavier/tests/it/main.rs`.

---

## 3. Copyright and licensing rules

Dictionaries, corpora, and voice datasets are protected by copyright even when they are publicly readable on a website. Follow the track below that matches your situation.

### If you are a regular user or community contributor (not the copyright holder)

You cannot copy or scrape a dictionary you do not own and commit it to this repository or publish it as an official pack. Many online resources (Webonary entries, printed dictionaries such as Urs Niggli's Mooré dictionary, and community websites like `mooreburkina.com`) do not carry an open redistribution licence. Some Hugging Face datasets include scraped entries without clear permission; always check the upstream source before reusing a dataset.

What you can do safely:

1. **Use verified open-licensed data.** Only submit or redistribute word lists and TTS weights that carry an explicit, compatible SPDX licence (such as `CC0-1.0`, `CC-BY-4.0`, `MIT`, `Apache-2.0`, or `LGPL-3.0-or-later` / `MPL-2.0` for external runtime language packs). Record the exact upstream URL, author, commit or date, and full licence text in `LICENCES/LICENCE.txt`.
2. **Keep private dictionaries local.** If you built a personal word list from books or notes you do not have permission to redistribute, keep it on your own machine in your local `WORDCRAFT_DICTIONARIES` or `language-packs` folder. Never commit it to Git or upload it to a public release.
3. **Contribute clean-room work.** Hand-written affix rules (`TRY`, `MAP`, `REP`, `SFX`, `PFX`), your own original example sentences, and code improvements are your own work and can be contributed under the workspace licence (`MIT OR Apache-2.0`).

### If you are a copyright holder or licence holder (researcher, lab, or dictionary author)

If you or your institution own the rights to a Mooré, Dioula, or Fulfulde dictionary, corpus, or TTS model and want Craft apps to ship or download it:

1. **Choose a clear SPDX licence.** For code or small embedded supplements inside this repository, use `MIT OR Apache-2.0` (the workspace licence). For standalone downloadable language packs or TTS models, `CC0-1.0`, `CC-BY-4.0`, `MIT`, `Apache-2.0`, `MPL-2.0`, or `LGPL-3.0-or-later` work cleanly because `craft-proof` displays each pack's `LICENCES/` files in the app's About window.
2. **Include complete attribution.** Put the SPDX identifier in `pack.toml` (`licence = "..."`) and include the full licence text, copyright holder name, and citation notice in `LICENCES/LICENCE.txt`.
3. **State provenance in your pull request.** Confirm in the PR description that you hold the rights (or have written authorization from the rights holder) to release the dataset under the chosen licence, and list any third-party sources included so maintainers can verify compliance with [AGENTS.md](../../AGENTS.md).
