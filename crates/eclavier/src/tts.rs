//! Extension point for future national-language Text-to-Speech (TTS) models.
//!
//! ## Objective (Honorable Mention)
//!
//! `craft-eclavier` v1 focuses strictly on deterministic, offline **typing and
//! writing** in Mooré (`mos`), Dioula (`dyu`), and Fulfulde (`ff`). Spoken
//! output (TTS) for Burkina Faso national languages is a dedicated future
//! objective: contributors with an open-licensed neural or concatenative TTS
//! model can implement [`SpeechSynthesizer`] without changing any typing code
//! in `craft-eclavier` or the host Craft apps (WordCraft, PdfCraft, DeckCraft).

use crate::AnbLanguage;

/// Input request for synthesizing national-language speech.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SynthesisRequest<'a> {
    /// Target national language (must not be [`AnbLanguage::Off`]).
    pub language: AnbLanguage,
    /// UTF-8 text in ANB orthography to speak.
    pub text: &'a str,
    /// Speaking rate multiplier (`1.0` = normal speed).
    pub rate: f32,
}

impl<'a> SynthesisRequest<'a> {
    /// Build a new synthesis request at normal speaking rate (`1.0`).
    #[must_use]
    pub const fn new(language: AnbLanguage, text: &'a str) -> Self {
        Self { language, text, rate: 1.0 }
    }
}

/// Synthesized mono PCM audio buffer returned by a [`SpeechSynthesizer`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SynthesizedAudio {
    /// Sample rate in Hz (e.g., `22_050` or `24_000`).
    pub sample_rate_hz: u32,
    /// Mono `f32` samples normalized to `-1.0..=1.0`.
    pub samples: Vec<f32>,
}

/// Error returned by a [`SpeechSynthesizer`] backend.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SynthesisError {
    /// No TTS backend or model is installed for the requested language.
    UnsupportedLanguage(AnbLanguage),
    /// The input text was empty or exceeded backend limits.
    InvalidInput,
    /// Backend-specific failure message.
    Backend(String),
}

/// Trait for future Mooré, Dioula, and Fulfulde TTS backends.
///
/// Apps can hold an `Option<Box<dyn SpeechSynthesizer>>` (or default to
/// [`UnavailableSynthesizer`]) so the UI can cleanly indicate when a national
/// language voice pack is not yet installed.
pub trait SpeechSynthesizer {
    /// Languages this synthesizer can actually speak.
    fn supported_languages(&self) -> &[AnbLanguage];

    /// Synthesize `request` into mono PCM audio.
    fn synthesize(&self, request: &SynthesisRequest<'_>) -> Result<SynthesizedAudio, SynthesisError>;
}

/// Default placeholder backend that honestly reports that no TTS model is
/// installed yet.
#[derive(Debug, Clone, Copy, Default)]
pub struct UnavailableSynthesizer;

impl SpeechSynthesizer for UnavailableSynthesizer {
    fn supported_languages(&self) -> &[AnbLanguage] {
        &[]
    }

    fn synthesize(&self, request: &SynthesisRequest<'_>) -> Result<SynthesizedAudio, SynthesisError> {
        Err(SynthesisError::UnsupportedLanguage(request.language))
    }
}
