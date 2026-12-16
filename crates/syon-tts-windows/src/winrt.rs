//! Llamadas a `Windows.Media.SpeechSynthesis`.

use syon_app::{SystemVoice, TtsError};
use windows::{
    Media::SpeechSynthesis::SpeechSynthesizer, Storage::Streams::DataReader, core::HSTRING,
};

fn failed(error: windows::core::Error) -> TtsError {
    TtsError::Failed(format!("la voz de Windows falló: {}", error.message()))
}

pub(crate) fn voices() -> Result<Vec<SystemVoice>, TtsError> {
    let mut found = Vec::new();
    for voice in SpeechSynthesizer::AllVoices().map_err(failed)? {
        found.push(SystemVoice {
            id: voice.Id().map_err(failed)?.to_string(),
            name: voice.DisplayName().map_err(failed)?.to_string(),
            language: voice.Language().map_err(failed)?.to_string(),
        });
    }
    found.sort_by_key(|voice| (!voice.language.starts_with("es"), voice.name.clone()));
    Ok(found)
}

/// El texto como WAV. Una voz que ya no está instalada deja la del sistema.
pub(crate) fn render(text: &str, voice: &str, speed: f32) -> Result<Vec<u8>, TtsError> {
    let synthesizer = SpeechSynthesizer::new().map_err(failed)?;
    if !voice.is_empty() {
        let wanted = HSTRING::from(voice);
        for candidate in SpeechSynthesizer::AllVoices().map_err(failed)? {
            if candidate.Id().map_err(failed)? == wanted {
                synthesizer.SetVoice(&candidate).map_err(failed)?;
                break;
            }
        }
    }
    synthesizer
        .Options()
        .and_then(|options| options.SetSpeakingRate(f64::from(speed.clamp(0.5, 2.0))))
        .map_err(failed)?;
    let stream = synthesizer
        .SynthesizeTextToStreamAsync(&HSTRING::from(text))
        .and_then(|operation| operation.join())
        .map_err(failed)?;
    let size = u32::try_from(stream.Size().map_err(failed)?)
        .map_err(|_| TtsError::Failed("el audio es demasiado grande".into()))?;
    let input = stream.GetInputStreamAt(0).map_err(failed)?;
    let reader = DataReader::CreateDataReader(&input).map_err(failed)?;
    reader
        .LoadAsync(size)
        .and_then(|operation| operation.join())
        .map_err(failed)?;
    let mut audio = vec![0; size as usize];
    reader.ReadBytes(&mut audio).map_err(failed)?;
    Ok(audio)
}
