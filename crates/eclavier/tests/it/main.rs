use craft_eclavier::diacritic::{DiacriticError, validate_diacritic};
use craft_eclavier::packs::{PackError, PackSpec, parse_word_list, write_language_pack};
use craft_eclavier::tts::{SpeechSynthesizer, SynthesisError, SynthesisRequest, UnavailableSynthesizer};
use craft_eclavier::{
    Action, AnbLanguage, CHAR_GLOTTAL, Diacritic, EClavierConfig, EClavierEngine, KeyStroke, KeyboardPreset, Modifiers, ShortcutKey, TriggerMode,
    active_special_keys, apply_diacritic_to_str, backspace_diacritic_or_char, backspace_grapheme, can_apply_diacritic, is_anb_vowel,
    letter_shortcut_hints, long_press_alternatives,
};

fn alt_gr(shift: bool) -> Modifiers {
    Modifiers { alt_gr: true, shift, ..Modifiers::default() }
}

fn alt_only(shift: bool) -> Modifiers {
    Modifiers { alt: true, shift, ..Modifiers::default() }
}

#[test]
fn language_tags_and_active_keys_match_anb_spec() {
    assert_eq!(AnbLanguage::Off.bcp47_tag(), None);
    assert_eq!(AnbLanguage::Moore.bcp47_tag(), Some("mos"));
    assert_eq!(AnbLanguage::Dioula.bcp47_tag(), Some("dyu"));
    assert_eq!(AnbLanguage::Fulfulde.bcp47_tag(), Some("ff"));

    assert_eq!(AnbLanguage::from_tag("mos"), Some(AnbLanguage::Moore));
    assert_eq!(AnbLanguage::from_tag("Mooré"), Some(AnbLanguage::Moore));
    assert_eq!(AnbLanguage::from_tag("dyu"), Some(AnbLanguage::Dioula));
    assert_eq!(AnbLanguage::from_tag("FF"), Some(AnbLanguage::Fulfulde));
    assert_eq!(AnbLanguage::from_tag("unknown"), None);

    assert_eq!(active_special_keys(AnbLanguage::Off, false), None);
    assert_eq!(active_special_keys(AnbLanguage::Moore, false), Some(['ɛ', 'ɩ', 'ʋ', CHAR_GLOTTAL, 'ŋ']));
    assert_eq!(active_special_keys(AnbLanguage::Moore, true), Some(['Ɛ', 'Ɩ', 'Ʋ', CHAR_GLOTTAL, 'Ŋ']));
    assert_eq!(active_special_keys(AnbLanguage::Dioula, false), Some(['ɛ', 'ɔ', 'ɲ', 'ŋ', CHAR_GLOTTAL]));
    assert_eq!(active_special_keys(AnbLanguage::Fulfulde, true), Some(['Ɓ', 'Ɗ', 'Ƴ', 'Ŋ', 'Ɲ']));
}

#[test]
fn shortcuts_respect_language_shift_and_trigger_mode() {
    let mut cfg = EClavierConfig::default();
    cfg.language = AnbLanguage::Moore;
    cfg.trigger_mode = TriggerMode::AltGrOnly;
    let mut engine = EClavierEngine::new(cfg);

    // AltGrOnly ignores plain Alt so desktop menu mnemonics (Alt+E, Alt+N) stay safe.
    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::E, modifiers: alt_only(false) }), None);

    // AltGr triggers Mooré mappings.
    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::E, modifiers: alt_gr(false) }), Some(Action::InsertChar('ɛ')));
    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::N, modifiers: alt_gr(true) }), Some(Action::InsertChar('Ŋ')));
    assert_eq!(
        engine.translate_keystroke(KeyStroke { key: ShortcutKey::Apostrophe, modifiers: alt_gr(false) }),
        Some(Action::InsertChar(CHAR_GLOTTAL))
    );
    // Fulfulde-only key is not bound in Mooré.
    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::B, modifiers: alt_gr(false) }), None);

    // Switching to AltOrAltGr enables plain Alt+<key>.
    engine.set_trigger_mode(TriggerMode::AltOrAltGr);
    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::I, modifiers: alt_only(false) }), Some(Action::InsertChar('ɩ')));
    // Ctrl+Alt without alt_gr flag and Command+Alt must never fire.
    assert_eq!(
        engine.translate_keystroke(KeyStroke { key: ShortcutKey::E, modifiers: Modifiers { alt: true, ctrl: true, ..Modifiers::default() } }),
        None
    );
    assert_eq!(
        engine.translate_keystroke(KeyStroke { key: ShortcutKey::E, modifiers: Modifiers { alt_gr: true, command: true, ..Modifiers::default() } }),
        None
    );

    // Dioula & Fulfulde shortcuts.
    engine.set_language(AnbLanguage::Dioula);
    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::O, modifiers: alt_only(false) }), Some(Action::InsertChar('ɔ')));
    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::G, modifiers: alt_only(true) }), Some(Action::InsertChar('Ɲ')));

    engine.set_language(AnbLanguage::Fulfulde);
    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::B, modifiers: alt_only(false) }), Some(Action::InsertChar('ɓ')));
    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::D, modifiers: alt_only(true) }), Some(Action::InsertChar('Ɗ')));
    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::Y, modifiers: alt_only(false) }), Some(Action::InsertChar('ƴ')));

    // Diacritics 1..4 work across all active languages.
    assert_eq!(
        engine.translate_keystroke(KeyStroke { key: ShortcutKey::Digit1, modifiers: alt_only(false) }),
        Some(Action::InsertDiacritic(Diacritic::LowTone))
    );
    assert_eq!(
        engine.translate_keystroke(KeyStroke { key: ShortcutKey::Digit2, modifiers: alt_only(false) }),
        Some(Action::InsertDiacritic(Diacritic::HighTone))
    );
    assert_eq!(
        engine.translate_keystroke(KeyStroke { key: ShortcutKey::Digit3, modifiers: alt_only(false) }),
        Some(Action::InsertDiacritic(Diacritic::CircumflexTone))
    );
    assert_eq!(
        engine.translate_keystroke(KeyStroke { key: ShortcutKey::Digit4, modifiers: alt_only(false) }),
        Some(Action::InsertDiacritic(Diacritic::Nasal))
    );

    // Off disables everything.
    engine.set_language(AnbLanguage::Off);
    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::Digit4, modifiers: alt_gr(false) }), None);
}

#[test]
fn diacritics_allow_nasal_plus_one_tone_on_anb_vowels_only() {
    assert!(is_anb_vowel('ɛ'));
    assert!(is_anb_vowel('Ʋ'));
    assert!(!is_anb_vowel('ŋ'));
    assert!(!is_anb_vowel('b'));

    // Empty and consonant rejected.
    assert_eq!(validate_diacritic("", Diacritic::HighTone), Err(DiacriticError::EmptyPrecedingText));
    assert_eq!(validate_diacritic("b", Diacritic::Nasal), Err(DiacriticError::NotAVowel));
    assert!(!can_apply_diacritic("ŋ", Diacritic::LowTone));

    // Vowel accepts nasal + one tone in either order, then rejects duplicates or a second tone.
    let mut text = String::from("ɛ");
    assert_eq!(apply_diacritic_to_str(&mut text, Diacritic::Nasal), Ok(()));
    assert_eq!(apply_diacritic_to_str(&mut text, Diacritic::Nasal), Err(DiacriticError::DuplicateMark));
    assert_eq!(apply_diacritic_to_str(&mut text, Diacritic::HighTone), Ok(()));
    assert_eq!(apply_diacritic_to_str(&mut text, Diacritic::LowTone), Err(DiacriticError::ToneAlreadyPresent));
    assert_eq!(text, "ɛ\u{0303}\u{0301}");

    // Peel-one-mark backspace removes one combining mark at a time (ɛ̃́ -> ɛ̃ -> ɛ -> empty).
    let mut peel = text.clone();
    assert!(backspace_diacritic_or_char(&mut peel));
    assert_eq!(peel, "ɛ\u{0303}");
    assert!(backspace_diacritic_or_char(&mut peel));
    assert_eq!(peel, "ɛ");
    assert!(backspace_diacritic_or_char(&mut peel));
    assert!(peel.is_empty());
    assert!(!backspace_diacritic_or_char(&mut peel));

    // Single grapheme backspace removes base vowel + both combining marks at once.
    assert!(backspace_grapheme(&mut text));
    assert!(text.is_empty());
    assert!(!backspace_grapheme(&mut text));
}

#[test]
fn azerty_preset_maps_altgr_k_to_glottal_stop() {
    let mut cfg = EClavierConfig::default();
    cfg.language = AnbLanguage::Moore;
    cfg.keyboard_preset = KeyboardPreset::Standard;
    let mut engine = EClavierEngine::new(cfg);

    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::K, modifiers: alt_gr(false) }), None);

    engine.set_keyboard_preset(KeyboardPreset::Azerty);
    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::K, modifiers: alt_gr(false) }), Some(Action::InsertChar(CHAR_GLOTTAL)));
    assert!(letter_shortcut_hints(AnbLanguage::Moore, KeyboardPreset::Azerty).iter().any(|h| h.key_label.contains('k')));

    // Fulfulde has no glottal stop, so AltGr+K stays unbound there.
    engine.set_language(AnbLanguage::Fulfulde);
    assert_eq!(engine.translate_keystroke(KeyStroke { key: ShortcutKey::K, modifiers: alt_gr(false) }), None);
}

#[test]
fn engine_buffer_enforces_byte_limit_and_null_guard() {
    let mut cfg = EClavierConfig::default();
    cfg.language = AnbLanguage::Moore;
    cfg.max_buffer_bytes = 4;
    let mut engine = EClavierEngine::new(cfg);

    assert!(!engine.push_char('\0'));
    assert!(engine.push_char('ɛ')); // 2 bytes
    assert!(engine.push_diacritic(Diacritic::Nasal).is_ok()); // +2 bytes = 4 bytes
    // Further marks or chars must fail cleanly without panicking.
    assert_eq!(engine.push_diacritic(Diacritic::HighTone), Err(DiacriticError::BufferFull));
    assert!(!engine.push_char('a'));
    assert_eq!(engine.text().len(), 4);
}

#[test]
fn long_press_and_tts_placeholder_behave_honestly() {
    assert!(long_press_alternatives('e').contains(&'ɛ'));
    assert!(long_press_alternatives('N').contains(&'ŋ'));
    assert!(long_press_alternatives('z').is_empty());

    let synth = UnavailableSynthesizer;
    assert!(synth.supported_languages().is_empty());
    let req = SynthesisRequest::new(AnbLanguage::Moore, "Ne y zaabre");
    assert_eq!(synth.synthesize(&req), Err(SynthesisError::UnsupportedLanguage(AnbLanguage::Moore)));
}

#[test]
fn craft_proof_loads_anb_packs_and_checks_spelling_and_suggestions() {
    let tmp = tempfile::tempdir().expect("create temp packs dir");

    // Reject invalid pack specs cleanly without panicking.
    let bad = PackSpec::new(AnbLanguage::Off, "MIT", "MIT", vec!["kibare".into()]);
    assert_eq!(write_language_pack(tmp.path(), &bad), Err(PackError::InactiveLanguage));
    let empty_words = PackSpec::new(AnbLanguage::Moore, "MIT", "MIT", vec![]);
    assert_eq!(write_language_pack(tmp.path(), &empty_words), Err(PackError::EmptyWordList));

    // Build Mooré (mos), Dioula (dyu), and Fulfulde (ff) packs.
    let moore_words = parse_word_list(
        "# Sample Mooré ANB lexicon for integration testing\n\
         kibare\n\
         laafi\n\
         bɛɛ\n\
         wʋsgo\n\
         yɩɩl\n\
         ŋa\n\
         kaʼa\n\
         tẽnga\n",
    );
    let dioula_words = parse_word_list("sɔgɔma\nbɛɛ\nɲuman\nkaʼa\n");
    let fulfulde_words = parse_word_list("jam\nɓiɗɗo\nƴamde\nŋari\nɲaamde\n");

    write_language_pack(tmp.path(), &PackSpec::new(AnbLanguage::Moore, "MIT OR Apache-2.0", "MIT OR Apache-2.0 test lexicon", moore_words))
        .expect("write mos pack");
    write_language_pack(tmp.path(), &PackSpec::new(AnbLanguage::Dioula, "MIT OR Apache-2.0", "MIT OR Apache-2.0 test lexicon", dioula_words))
        .expect("write dyu pack");
    write_language_pack(tmp.path(), &PackSpec::new(AnbLanguage::Fulfulde, "MIT OR Apache-2.0", "MIT OR Apache-2.0 test lexicon", fulfulde_words))
        .expect("write ff pack");

    // Point craft-proof at our generated packs directory and verify discovery.
    craft_proof::packs::set_packs_dir(Some(tmp.path().to_path_buf()));
    assert!(craft_proof::packs::load_errors().is_empty(), "unexpected pack load errors: {:?}", craft_proof::packs::load_errors());

    let installed: Vec<String> = craft_proof::packs::installed().into_iter().map(|p| p.locale).collect();
    assert_eq!(installed, vec!["dyu", "ff", "mos"]);

    let mos = craft_proof::ProofLang::from_tag(AnbLanguage::Moore.bcp47_tag());
    let dyu = craft_proof::ProofLang::from_tag(AnbLanguage::Dioula.bcp47_tag());
    let ff = craft_proof::ProofLang::from_tag(AnbLanguage::Fulfulde.bcp47_tag());
    assert!(mos.is_proofed());
    assert!(dyu.is_proofed());
    assert!(ff.is_proofed());

    let opts = craft_proof::Options::default();

    // Valid ANB text (including ɛ, ɩ, ʋ, ŋ, ʼ, combining nasal) passes with 0 spelling issues.
    let valid_moore = "kibare laafi bɛɛ wʋsgo yɩɩl kaʼa tẽnga";
    let moore_issues = craft_proof::check_text_with(valid_moore, &[(0..valid_moore.len(), mos)], &opts, true, false);
    assert!(moore_issues.is_empty(), "valid Mooré flagged: {moore_issues:?}");

    // Straight ASCII apostrophe normalizes via ICONV to ANB glottal ʼ.
    let straight_glottal = "ka'a";
    let glottal_issues = craft_proof::check_text_with(straight_glottal, &[(0..straight_glottal.len(), mos)], &opts, true, false);
    assert!(glottal_issues.is_empty(), "ICONV glottal failed: {glottal_issues:?}");

    // ASCII approximation ("wusgo" instead of "wʋsgo") is flagged AND suggests "wʋsgo".
    let typo_moore = "wusgo";
    let typo_issues = craft_proof::check_text_with(typo_moore, &[(0..typo_moore.len(), mos)], &opts, true, false);
    assert_eq!(typo_issues.len(), 1);
    let moore_suggestions = craft_proof::suggest_in("wusgo", 5, mos);
    assert!(moore_suggestions.iter().any(|s| s == "wʋsgo"), "expected 'wʋsgo' in Mooré suggestions, got: {moore_suggestions:?}");

    // Dioula: valid ANB passes; "sogoma" suggests "sɔgɔma".
    let valid_dioula = "sɔgɔma bɛɛ ɲuman";
    assert!(craft_proof::check_text_with(valid_dioula, &[(0..valid_dioula.len(), dyu)], &opts, true, false).is_empty());
    let dioula_suggestions = craft_proof::suggest_in("sogoma", 5, dyu);
    assert!(dioula_suggestions.iter().any(|s| s == "sɔgɔma"), "expected 'sɔgɔma' in Dioula suggestions, got: {dioula_suggestions:?}");

    // Fulfulde: valid ANB passes; "yamde" suggests "ƴamde".
    let valid_ff = "jam ɓiɗɗo ƴamde ŋari ɲaamde";
    assert!(craft_proof::check_text_with(valid_ff, &[(0..valid_ff.len(), ff)], &opts, true, false).is_empty());
    let ff_suggestions = craft_proof::suggest_in("yamde", 5, ff);
    assert!(ff_suggestions.iter().any(|s| s == "ƴamde"), "expected 'ƴamde' in Fulfulde suggestions, got: {ff_suggestions:?}");

    // Clean up global pack directory state.
    craft_proof::packs::set_packs_dir(None);
}

#[cfg(feature = "ui")]
#[test]
fn ui_collect_key_actions_consumes_matched_key_and_companion_text() {
    use craft_eclavier::ui::{EClavierBar, collect_key_actions};
    use egui::{Context, Event, Key, Modifiers as EguiModifiers, RawInput};

    let ctx = Context::default();
    let mut cfg = EClavierConfig::default();
    cfg.language = AnbLanguage::Moore;
    cfg.trigger_mode = TriggerMode::AltGrOnly;
    let mut engine = EClavierEngine::new(cfg);

    let trigger_mods = if cfg!(target_os = "windows") {
        EguiModifiers { alt: true, ctrl: true, ..EguiModifiers::NONE }
    } else {
        EguiModifiers { alt: true, ..EguiModifiers::NONE }
    };

    let raw = RawInput {
        events: vec![
            // Unrelated text before the shortcut must survive.
            Event::Text("a".to_owned()),
            // AltGr+E in Mooré must emit InsertChar('ɛ') and be consumed
            // together with the OS-generated companion Event::Text("€").
            Event::Key { key: Key::E, physical_key: None, pressed: true, repeat: false, modifiers: trigger_mods },
            Event::Text("€".to_owned()),
            // Unmatched key + text after the shortcut must survive.
            Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: EguiModifiers::NONE },
            Event::Text("b".to_owned()),
            // AltGr+4 emits nasal combining mark and is consumed even with no companion text.
            Event::Key { key: Key::Num4, physical_key: None, pressed: true, repeat: false, modifiers: trigger_mods },
        ],
        ..RawInput::default()
    };

    let mut collected = Vec::new();
    let mut remaining_events = Vec::new();
    let mut output = ctx.run_ui(raw, |ui| {
        collected = collect_key_actions(ui.ctx(), &engine);
        remaining_events = ui.ctx().input(|i| i.events.clone());
        let _ = EClavierBar::show(ui, &mut engine);
    });
    output.textures_delta.clear();

    assert_eq!(collected, vec![Action::InsertChar('ɛ'), Action::InsertDiacritic(Diacritic::Nasal)]);
    assert!(
        !remaining_events.iter().any(|e| matches!(e, Event::Key { key: Key::E | Key::Num4, .. }) || matches!(e, Event::Text(t) if t == "€")),
        "matched shortcut key or companion text leaked into egui events: {remaining_events:?}"
    );
    assert!(remaining_events.iter().any(|e| matches!(e, Event::Text(t) if t == "a")));
    assert!(remaining_events.iter().any(|e| matches!(e, Event::Text(t) if t == "b")));
    assert!(remaining_events.iter().any(|e| matches!(e, Event::Key { key: Key::A, pressed: true, .. })));

    // AZERTY unshifted top-row key 4 reports logical Key::Quote with physical_key Some(Key::Num4).
    engine.set_keyboard_preset(KeyboardPreset::Azerty);
    let azerty_raw = RawInput {
        events: vec![
            Event::Key { key: Key::Quote, physical_key: Some(Key::Num4), pressed: true, repeat: false, modifiers: trigger_mods },
            Event::Text("{".to_owned()),
        ],
        ..RawInput::default()
    };
    let mut azerty_actions = Vec::new();
    let mut azerty_out = ctx.run_ui(azerty_raw, |ui| {
        azerty_actions = collect_key_actions(ui.ctx(), &engine);
    });
    azerty_out.textures_delta.clear();
    assert_eq!(azerty_actions, vec![Action::InsertDiacritic(Diacritic::Nasal)]);
}
