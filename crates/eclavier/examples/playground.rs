//! Interactive desktop playground for testing `craft-eclavier` live.
//!
//! Run with:
//! `cargo run -p craft-eclavier --example playground --features ui`

use craft_eclavier::diacritic::{DiacriticError, validate_diacritic};
use craft_eclavier::ui::{EClavierBar, collect_key_actions};
use craft_eclavier::{
    Action, AnbLanguage, EClavierConfig, EClavierEngine, KeyboardPreset, TriggerMode, backspace_diacritic_or_char, backspace_grapheme,
};
use egui::text::{CCursor, CCursorRange};
use egui::{CentralPanel, FontData, FontDefinitions, FontFamily, Id, TextEdit, Visuals};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("E-Clavier Playground (Mooré · Dioula · Fulfuldé)")
            .with_inner_size([780.0, 520.0])
            .with_min_inner_size([560.0, 380.0]),
        ..Default::default()
    };

    eframe::run_native(
        "E-Clavier Playground",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(Visuals::light());
            install_anb_system_font(&cc.egui_ctx);
            Ok(Box::new(PlaygroundApp::new()))
        }),
    )
}

/// Load a system font that covers Latin Extended-B (`ɛ ɩ ʋ ɔ ŋ ɲ ɓ ɗ ƴ ʼ`)
/// and combining diacritical marks so ANB characters render cleanly instead of
/// falling back to missing-glyph boxes.
fn install_anb_system_font(ctx: &egui::Context) {
    let candidates: &[&str] = if cfg!(target_os = "windows") {
        &[r"C:\Windows\Fonts\segoeui.ttf", r"C:\Windows\Fonts\arial.ttf"]
    } else if cfg!(target_os = "macos") {
        &["/System/Library/Fonts/Supplemental/Arial Unicode.ttf", "/System/Library/Fonts/SFNS.ttf"]
    } else {
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
        ]
    };

    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = FontDefinitions::default();
            fonts.font_data.insert("anb_system".to_owned(), FontData::from_owned(bytes).into());
            if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
                family.insert(0, "anb_system".to_owned());
            }
            if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
                family.push("anb_system".to_owned());
            }
            ctx.set_fonts(fonts);
            return;
        }
    }
}

struct PlaygroundApp {
    engine: EClavierEngine,
    text: String,
    editor_id: Id,
    status: String,
    last_caret_chars: usize,
}

impl PlaygroundApp {
    fn new() -> Self {
        let mut cfg = EClavierConfig::default();
        cfg.language = AnbLanguage::Moore;
        cfg.trigger_mode = TriggerMode::AltGrOnly;
        cfg.keyboard_preset = KeyboardPreset::Azerty;
        Self {
            engine: EClavierEngine::new(cfg),
            text: String::new(),
            editor_id: Id::unique("eclavier_playground_editor"),
            status: "Prêt. Cliquez sur « ? » dans la barre pour voir les combinaisons de touches.".to_owned(),
            last_caret_chars: 0,
        }
    }

    fn apply_action(&mut self, ctx: &egui::Context, action: Action) {
        let (start_char, end_char) = self.current_selection_chars(ctx);
        let start_byte = char_to_byte_index(&self.text, start_char);
        let end_byte = char_to_byte_index(&self.text, end_char);

        let new_caret = match action {
            Action::InsertChar(ch) => {
                let mut buf = [0u8; 4];
                let s = ch.encode_utf8(&mut buf);
                self.text.replace_range(start_byte..end_byte, s);
                self.status = format!("Inserted '{}' (U+{:04X})", ch, ch as u32);
                start_char + 1
            }
            Action::InsertDiacritic(d) => {
                let prefix = &self.text[..start_byte];
                match validate_diacritic(prefix, d) {
                    Ok(()) => {
                        let mut buf = [0u8; 4];
                        let s = d.as_char().encode_utf8(&mut buf);
                        self.text.replace_range(start_byte..end_byte, s);
                        self.status = format!("Applied {} (U+{:04X})", d.accessible_name(), d.as_char() as u32);
                        start_char + 1
                    }
                    Err(err) => {
                        self.status = format!("Diacritic blocked: {}", describe_diacritic_error(err));
                        start_char
                    }
                }
            }
            Action::BackspaceMark => {
                if start_byte != end_byte {
                    self.text.replace_range(start_byte..end_byte, "");
                    self.status = "Sélection supprimée".to_owned();
                    start_char
                } else {
                    let mut prefix = self.text[..start_byte].to_owned();
                    if backspace_diacritic_or_char(&mut prefix) {
                        let remaining = self.text[start_byte..].to_owned();
                        let next_char = prefix.chars().count();
                        self.text = prefix;
                        self.text.push_str(&remaining);
                        self.status = "Diacritique ou caractère retiré".to_owned();
                        next_char
                    } else {
                        start_char
                    }
                }
            }
            Action::BackspaceGrapheme => {
                if start_byte != end_byte {
                    self.text.replace_range(start_byte..end_byte, "");
                    self.status = "Deleted selection".to_owned();
                    start_char
                } else {
                    let mut prefix = self.text[..start_byte].to_owned();
                    let removed = backspace_grapheme(&mut prefix);
                    if removed {
                        let remaining = self.text[start_byte..].to_owned();
                        let next_char = prefix.chars().count();
                        self.text = prefix;
                        self.text.push_str(&remaining);
                        self.status = "Deleted grapheme".to_owned();
                        next_char
                    } else {
                        start_char
                    }
                }
            }
            _ => start_char,
        };

        self.last_caret_chars = new_caret;
        if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, self.editor_id) {
            state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(new_caret))));
            state.store(ctx, self.editor_id);
        }
    }

    fn current_selection_chars(&self, ctx: &egui::Context) -> (usize, usize) {
        let len_chars = self.text.chars().count();
        if let Some(state) = egui::text_edit::TextEditState::load(ctx, self.editor_id)
            && let Some(range) = state.cursor.char_range()
        {
            let [lo, hi] = range.sorted_cursors();
            let lo_idx: usize = lo.index.into();
            let hi_idx: usize = hi.index.into();
            return (lo_idx.min(len_chars), hi_idx.min(len_chars));
        }
        let pos = self.last_caret_chars.min(len_chars);
        (pos, pos)
    }
}

impl eframe::App for PlaygroundApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // 1. Intercept and consume physical-keyboard E-Clavier shortcuts BEFORE
        //    the TextEdit reads input, so matched keys never double-insert.
        let key_actions = collect_key_actions(&ctx, &self.engine);
        for action in key_actions {
            self.apply_action(&ctx, action);
        }

        CentralPanel::default().show(ui, |ui| {
            // 2. Top toolbar: E-Clavier controls + utility buttons.
            ui.horizontal_wrapped(|ui| {
                if let Some(action) = EClavierBar::show(ui, &mut self.engine) {
                    self.apply_action(&ctx, action);
                    ctx.memory_mut(|m| m.request_focus(self.editor_id));
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Effacer").clicked() {
                        self.text.clear();
                        self.last_caret_chars = 0;
                        self.status = "Texte effacé.".to_owned();
                    }
                    if ui.button("Tout copier").clicked() {
                        ctx.copy_text(self.text.clone());
                        self.status = format!("{} caractères copiés dans le presse-papiers.", self.text.chars().count());
                    }
                });
            });

            ui.separator();
            ui.add_space(4.0);

            // 3. Main writing surface (supports normal typing, Ctrl+C/V/X/A, selection, etc.).
            let editor_height = (ui.available_height() - 32.0).max(180.0);
            let output = ui
                .allocate_ui(egui::vec2(ui.available_width(), editor_height), |ui| {
                    TextEdit::multiline(&mut self.text)
                        .id(self.editor_id)
                        .hint_text("Écrivez ici… Cliquez sur « ? » pour afficher le guide des raccourcis.")
                        .desired_width(f32::INFINITY)
                        .desired_rows(14)
                        .font(egui::TextStyle::Body)
                        .show(ui)
                })
                .inner;

            if let Some(range) = output.cursor_range {
                self.last_caret_chars = range.primary.index.into();
            }

            // 4. Bottom status strip: live feedback + Unicode codepoints before caret.
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.strong(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (caret, _) = self.current_selection_chars(&ctx);
                    let preview = codepoints_before_caret(&self.text, caret);
                    ui.monospace(preview);
                });
            });
        });
    }
}

fn char_to_byte_index(s: &str, char_idx: usize) -> usize {
    s.char_indices().nth(char_idx).map_or(s.len(), |(byte_idx, _)| byte_idx)
}

fn describe_diacritic_error(err: DiacriticError) -> &'static str {
    match err {
        DiacriticError::EmptyPrecedingText => "tapez d'abord une voyelle",
        DiacriticError::NotAVowel => "les diacritiques s'appliquent uniquement aux voyelles ANB",
        DiacriticError::DuplicateMark => "ce diacritique est déjà présent sur la voyelle",
        DiacriticError::ToneAlreadyPresent => "la voyelle porte déjà un ton",
        DiacriticError::BufferFull => "limite du tampon atteinte",
        _ => "diacritique invalide",
    }
}

fn codepoints_before_caret(text: &str, caret_chars: usize) -> String {
    let byte_end = char_to_byte_index(text, caret_chars);
    let prefix = &text[..byte_end];
    let tail: Vec<char> = prefix.chars().rev().take(4).collect();
    if tail.is_empty() {
        return "Curseur : début".to_owned();
    }
    let parts: Vec<String> = tail.into_iter().rev().map(|c| format!("U+{:04X}", c as u32)).collect();
    format!("Avant curseur : {}", parts.join(" "))
}
