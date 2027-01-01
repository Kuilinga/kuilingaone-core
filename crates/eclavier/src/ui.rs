//! Optional `egui` toolbar and physical-keyboard shortcut interceptor for
//! Craft apps (WordCraft, PdfCraft, DeckCraft, etc.).

use egui::{Event, Key, Ui};

use crate::diacritic::Diacritic;
use crate::keymap::{DIACRITIC_SHORTCUT_HINTS, KeyStroke, KeyboardPreset, Modifiers, ShortcutKey, letter_shortcut_hints};
use crate::{Action, AnbLanguage, EClavierEngine, TriggerMode};

/// Map an `egui::Key` (plus optional `physical_key` for AZERTY top-row digits
/// `& é " '`) to a [`ShortcutKey`] if E-Clavier binds it.
fn egui_key_to_shortcut(key: Key, physical_key: Option<Key>, preset: KeyboardPreset) -> Option<ShortcutKey> {
    // On French AZERTY, unshifted top-row keys 1..4 report `& é " '` as their
    // logical key while `physical_key` is still `Key::Num1..Key::Num4`.
    if matches!(preset, KeyboardPreset::Azerty)
        && let Some(digit) = physical_digit_key(physical_key)
    {
        return Some(digit);
    }

    match key {
        Key::B => Some(ShortcutKey::B),
        Key::D => Some(ShortcutKey::D),
        Key::E => Some(ShortcutKey::E),
        Key::G => Some(ShortcutKey::G),
        Key::I => Some(ShortcutKey::I),
        Key::K => Some(ShortcutKey::K),
        Key::N => Some(ShortcutKey::N),
        Key::O => Some(ShortcutKey::O),
        Key::U => Some(ShortcutKey::U),
        Key::Y => Some(ShortcutKey::Y),
        Key::Quote => Some(ShortcutKey::Apostrophe),
        Key::Num1 => Some(ShortcutKey::Digit1),
        Key::Num2 => Some(ShortcutKey::Digit2),
        Key::Num3 => Some(ShortcutKey::Digit3),
        Key::Num4 => Some(ShortcutKey::Digit4),
        _ => physical_digit_key(physical_key),
    }
}

fn physical_digit_key(physical_key: Option<Key>) -> Option<ShortcutKey> {
    match physical_key {
        Some(Key::Num1) => Some(ShortcutKey::Digit1),
        Some(Key::Num2) => Some(ShortcutKey::Digit2),
        Some(Key::Num3) => Some(ShortcutKey::Digit3),
        Some(Key::Num4) => Some(ShortcutKey::Digit4),
        _ => None,
    }
}

/// Convert `egui::Modifiers` into E-Clavier [`Modifiers`].
///
/// `egui` does not distinguish Left Alt from Right Alt (`AltGr` / `Option`).
/// - On Windows (`windows_altgr_semantics = true`), `AltGr` sets both `ctrl`
///   and `alt` (without `mac_cmd`), while plain Left `Alt` sets `alt` only.
/// - On Linux, macOS, and web (`windows_altgr_semantics = false`), Right Alt /
///   `Option` sets `alt` without `ctrl` or `mac_cmd`, so `alt && !ctrl && !mac_cmd`
///   is treated as `alt_gr` to keep the default [`TriggerMode::AltGrOnly`] working
///   while still ignoring `Ctrl+Alt` system shortcuts.
fn egui_modifiers_to_eclavier_for_platform(mods: egui::Modifiers, windows_altgr_semantics: bool) -> Modifiers {
    let alt_gr = if windows_altgr_semantics { mods.alt && mods.ctrl && !mods.mac_cmd } else { mods.alt && !mods.ctrl && !mods.mac_cmd };
    Modifiers { alt: mods.alt, alt_gr, shift: mods.shift, ctrl: mods.ctrl, command: mods.mac_cmd }
}

fn egui_modifiers_to_eclavier(mods: egui::Modifiers) -> Modifiers {
    egui_modifiers_to_eclavier_for_platform(mods, cfg!(target_os = "windows"))
}

/// Inspect `events`, consume any events matched by physical-keyboard E-Clavier
/// shortcuts (along with any immediately following companion `Event::Text`
/// emitted by the OS for that keypress), and return the resulting [`Action`]s.
///
/// Use this from a `raw_input_hook` / `ViewportHooks::raw_input` callback when
/// the host framework converts `egui::RawInput` into its own editor events
/// before `ui` runs.
#[must_use]
pub fn collect_key_actions_from_events(events: &mut Vec<Event>, engine: &EClavierEngine) -> Vec<Action> {
    if !engine.language().is_active() {
        return Vec::new();
    }

    let mut actions = Vec::new();
    let mut suppress_next_text = false;
    let preset = engine.keyboard_preset();
    events.retain(|event| match event {
        Event::Key { key, physical_key, pressed: true, modifiers, .. } => {
            if let Some(shortcut_key) = egui_key_to_shortcut(*key, *physical_key, preset) {
                let stroke = KeyStroke { key: shortcut_key, modifiers: egui_modifiers_to_eclavier(*modifiers) };
                if let Some(action) = engine.translate_keystroke(stroke) {
                    actions.push(action);
                    suppress_next_text = true;
                    return false;
                }
            }
            suppress_next_text = false;
            true
        }
        Event::Text(_) if suppress_next_text => {
            suppress_next_text = false;
            false
        }
        _ => {
            suppress_next_text = false;
            true
        }
    });
    actions
}

/// Inspect the current frame's `egui` input events, consume any events matched
/// by physical-keyboard E-Clavier shortcuts (along with any immediately
/// following companion `Event::Text` emitted by the OS for that keypress), and
/// return the resulting [`Action`]s.
///
/// Call this before passing keyboard input to your text editor. When
/// `engine.language()` is [`AnbLanguage::Off`], this leaves all events
/// untouched and returns an empty `Vec`.
#[must_use]
pub fn collect_key_actions(ctx: &egui::Context, engine: &EClavierEngine) -> Vec<Action> {
    if !engine.language().is_active() {
        return Vec::new();
    }

    ctx.input_mut(|input| collect_key_actions_from_events(&mut input.events, engine))
}

/// Compact `egui` toolbar for selecting a national language and inserting ANB
/// special characters or combining diacritics by click.
pub struct EClavierBar;

impl EClavierBar {
    /// Render the E-Clavier toolbar into `ui` and return any [`Action`]
    /// triggered by clicking a button in this frame.
    pub fn show(ui: &mut Ui, engine: &mut EClavierEngine) -> Option<Action> {
        let mut emitted = None;

        ui.horizontal_wrapped(|ui| {
            Self::show_language_selector(ui, engine);

            if engine.language().is_active() {
                ui.separator();
                if let Some(action) = Self::show_special_keys(ui, engine) {
                    emitted = Some(action);
                }
                ui.separator();
                if let Some(action) = Self::show_diacritic_keys(ui) {
                    emitted = Some(action);
                }
                ui.separator();
                Self::show_trigger_toggle(ui, engine);
                Self::show_shortcuts_popover(ui, engine);
            }
        });

        emitted
    }

    fn show_language_selector(ui: &mut Ui, engine: &mut EClavierEngine) {
        let mut selected = engine.language();
        ui.selectable_value(&mut selected, AnbLanguage::Off, AnbLanguage::Off.display_name());
        for &lang in AnbLanguage::ALL_ACTIVE {
            ui.selectable_value(&mut selected, lang, lang.display_name());
        }
        if selected != engine.language() {
            engine.set_language(selected);
        }
    }

    fn show_special_keys(ui: &mut Ui, engine: &mut EClavierEngine) -> Option<Action> {
        let mut emitted = None;

        let shift_label = if engine.is_shift() { "⇧ ON" } else { "⇧" };
        if ui.selectable_label(engine.is_shift(), shift_label).on_hover_text("Toggle uppercase ANB letters").clicked() {
            engine.set_shift(!engine.is_shift());
        }

        if let Some(keys) = engine.active_special_keys() {
            for ch in keys {
                let mut buf = [0u8; 4];
                let label: &str = ch.encode_utf8(&mut buf);
                if ui.button(label).clicked() {
                    emitted = Some(Action::InsertChar(ch));
                }
            }
        }

        emitted
    }

    fn show_diacritic_keys(ui: &mut Ui) -> Option<Action> {
        let mut emitted = None;
        for &diacritic in Diacritic::ALL {
            if ui.button(diacritic.button_label()).on_hover_text(diacritic.accessible_name()).clicked() {
                emitted = Some(Action::InsertDiacritic(diacritic));
            }
        }
        emitted
    }

    fn show_trigger_toggle(ui: &mut Ui, engine: &mut EClavierEngine) {
        let alt_enabled = matches!(engine.config().trigger_mode, TriggerMode::AltOrAltGr);
        let label = if alt_enabled { "Alt / AltGr" } else { "AltGr" };
        if ui.selectable_label(alt_enabled, label).on_hover_text("Switch between AltGr-only (safe for menus) and Alt+key shortcuts").clicked() {
            let next = if alt_enabled { TriggerMode::AltGrOnly } else { TriggerMode::AltOrAltGr };
            engine.set_trigger_mode(next);
        }
    }

    /// Render the `?` keyboard-shortcuts popover (active language + preset
    /// toggle + optional "Show all languages" view).
    pub fn show_shortcuts_popover(ui: &mut Ui, engine: &mut EClavierEngine) {
        let show_all_id = egui::Id::unique("eclavier_shortcuts_show_all");
        let trigger_prefix = match engine.config().trigger_mode {
            TriggerMode::AltGrOnly => "AltGr",
            TriggerMode::AltOrAltGr => "Alt / AltGr",
        };

        egui::containers::menu::MenuButton::new("?").ui(ui, |ui| {
            ui.set_min_width(290.0);
            ui.horizontal(|ui| {
                ui.strong("Keyboard shortcuts");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut preset = engine.keyboard_preset();
                    ui.selectable_value(&mut preset, KeyboardPreset::Azerty, KeyboardPreset::Azerty.display_name());
                    ui.selectable_value(&mut preset, KeyboardPreset::Standard, KeyboardPreset::Standard.display_name());
                    if preset != engine.keyboard_preset() {
                        engine.set_keyboard_preset(preset);
                    }
                });
            });
            ui.small(format!("Hold {trigger_prefix} + key (+ Shift for uppercase)"));
            ui.separator();

            let mut show_all = ui.ctx().data(|d| d.get_temp::<bool>(show_all_id)).unwrap_or(false);
            let languages: &[AnbLanguage] = if show_all { AnbLanguage::ALL_ACTIVE } else { &[engine.language()] };

            for (idx, &lang) in languages.iter().enumerate() {
                if idx > 0 {
                    ui.add_space(4.0);
                }
                if show_all {
                    ui.strong(lang.display_name());
                }
                egui::Grid::new(("eclavier_letter_grid", idx)).num_columns(3).spacing([14.0, 4.0]).show(ui, |ui| {
                    for hint in letter_shortcut_hints(lang, engine.keyboard_preset()) {
                        ui.monospace(format!("{trigger_prefix} + {}", hint.key_label));
                        ui.strong(hint.output);
                        ui.label(hint.description);
                        ui.end_row();
                    }
                });
            }

            ui.separator();
            ui.strong("Tone & nasalization marks (vowels only, top-row 1–4)");
            egui::Grid::new("eclavier_diacritic_grid").num_columns(3).spacing([14.0, 4.0]).show(ui, |ui| {
                for hint in DIACRITIC_SHORTCUT_HINTS {
                    ui.monospace(format!("{trigger_prefix} + {}", hint.key_label));
                    ui.strong(hint.output);
                    ui.label(hint.description);
                    ui.end_row();
                }
            });
            ui.small("Max 1 nasalization + 1 tone per ANB vowel (e.g. ɛ̃́). Backspace removes 1 mark at a time.");
            ui.separator();
            if ui.checkbox(&mut show_all, "Show all languages").changed() {
                ui.ctx().data_mut(|d| d.insert_temp(show_all_id, show_all));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::egui_modifiers_to_eclavier_for_platform;
    use crate::TriggerMode;

    #[test]
    fn platform_altgr_semantics_work_on_windows_and_unix() {
        let alt_only = egui::Modifiers { alt: true, ..egui::Modifiers::NONE };
        let ctrl_alt = egui::Modifiers { alt: true, ctrl: true, ..egui::Modifiers::NONE };
        let cmd_alt = egui::Modifiers { alt: true, mac_cmd: true, ..egui::Modifiers::NONE };

        // Windows: Ctrl+Alt is AltGr; plain Alt is blocked in AltGrOnly and allowed in AltOrAltGr.
        let win_altgr = egui_modifiers_to_eclavier_for_platform(ctrl_alt, true);
        let win_alt = egui_modifiers_to_eclavier_for_platform(alt_only, true);
        assert!(win_altgr.triggers(TriggerMode::AltGrOnly));
        assert!(!win_alt.triggers(TriggerMode::AltGrOnly));
        assert!(win_alt.triggers(TriggerMode::AltOrAltGr));

        // Linux/macOS/web: Right Alt / Option reports as alt without ctrl; Ctrl+Alt and Cmd+Alt do not fire.
        let unix_option = egui_modifiers_to_eclavier_for_platform(alt_only, false);
        let unix_ctrl_alt = egui_modifiers_to_eclavier_for_platform(ctrl_alt, false);
        let unix_cmd_alt = egui_modifiers_to_eclavier_for_platform(cmd_alt, false);
        assert!(unix_option.triggers(TriggerMode::AltGrOnly));
        assert!(!unix_ctrl_alt.triggers(TriggerMode::AltGrOnly));
        assert!(!unix_cmd_alt.triggers(TriggerMode::AltGrOnly));
    }
}
