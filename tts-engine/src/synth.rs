//! One voice, loaded and ready: text in, samples out.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::thread;

use loqui_g2p::OovFallback;
use loqui_kokoro::{Blend, Device, Kokoro, KokoroModel, MAX_PHONEMES, SAMPLE_RATE, Voice, post};
use ort::session::Session;
use ort::value::Tensor;
use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

use crate::{g2p, tempo};

pub struct Audio {
    pub samples: Vec<f32>,
    pub rate: u32,
}

pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("FOLIVOX_TTS_DATA") {
        return dir.into();
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("folivox")
}

/// Half of the logical CPUs: all of them is slower and starves the reader.
fn threads() -> usize {
    thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1))
}

fn text_of<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[derive(Deserialize)]
struct PiperConfig {
    audio: PiperAudio,
    inference: PiperInference,
    espeak: PiperEspeak,
    #[serde(default)]
    phoneme_type: Option<String>,
    phoneme_id_map: HashMap<String, Vec<i64>>,
}

#[derive(Deserialize)]
struct PiperAudio {
    sample_rate: u32,
}

#[derive(Deserialize)]
struct PiperInference {
    noise_scale: f32,
    length_scale: f32,
    noise_w: f32,
}

#[derive(Deserialize)]
struct PiperEspeak {
    voice: String,
}

pub struct Piper {
    session: Session,
    config: PiperConfig,
}

impl Piper {
    fn load(model: &Path) -> Result<Self, String> {
        let config = std::fs::read(model.with_extension("onnx.json")).map_err(text_of)?;
        let config: PiperConfig = serde_json::from_slice(&config).map_err(text_of)?;
        if !matches!(
            config.phoneme_type.as_deref(),
            None | Some("espeak" | "text" | "PhonemeType.ESPEAK")
        ) {
            return Err("This Piper voice uses a phoneme type that is not supported yet.".into());
        }
        let session = Session::builder()
            .map_err(text_of)?
            .with_intra_threads(threads())
            .map_err(text_of)?
            .commit_from_file(model)
            .map_err(text_of)?;
        Ok(Self { session, config })
    }

    /// Phoneme ids laid out as piper-phonemize does: ^ _ a _ b _ $
    fn ids(&self, phonemes: &str) -> Vec<i64> {
        let map = &self.config.phoneme_id_map;
        let get = |key: &str| map.get(key).into_iter().flatten().copied();
        let mut ids: Vec<i64> = get("^").chain(get("_")).collect();
        for c in phonemes.nfd() {
            if let Some(found) = map.get(c.to_string().as_str()) {
                ids.extend(found);
                ids.extend(get("_"));
            }
        }
        ids.extend(get("$"));
        ids
    }

    fn speak(&mut self, text: &str) -> Result<Vec<f32>, String> {
        let phonemes = if self.config.phoneme_type.as_deref() == Some("text") {
            text.to_lowercase()
        } else {
            g2p::espeak::phonemize(text, &self.config.espeak.voice, false)?
        };
        let ids = self.ids(&phonemes);
        let inference = &self.config.inference;
        let scales = vec![
            inference.noise_scale,
            inference.length_scale,
            inference.noise_w,
        ];
        let length = ids.len();
        let input = Tensor::from_array(([1usize, length], ids)).map_err(text_of)?;
        let lengths = Tensor::from_array(([1usize], vec![length as i64])).map_err(text_of)?;
        let scales = Tensor::from_array(([3usize], scales)).map_err(text_of)?;
        let outputs = self
            .session
            .run(ort::inputs!["input" => input, "input_lengths" => lengths, "scales" => scales])
            .map_err(text_of)?;
        let (_, samples) = outputs["output"]
            .try_extract_tensor::<f32>()
            .map_err(text_of)?;
        Ok(samples.to_vec())
    }
}

enum Phonemizer {
    Espeak(&'static str),
    Japanese(Box<g2p::ja::Japanese>),
    Chinese(Box<g2p::zh::Chinese>),
}

enum Loaded {
    English(Box<Kokoro>, Blend),
    Kokoro(Box<KokoroModel>, Box<Voice>, Phonemizer),
    Piper(Box<Piper>),
}

pub struct Speaker {
    pub id: String,
    loaded: Loaded,
}

fn kokoro_model() -> Result<KokoroModel, String> {
    KokoroModel::load(&data_dir().join("model.onnx"), Device::Cpu, Some(threads())).map_err(text_of)
}

/// Cuts a long phoneme string at punctuation or spaces into pieces Kokoro takes.
fn pieces(mut phonemes: &str) -> Vec<&str> {
    let mut out = Vec::new();
    while phonemes.chars().count() > MAX_PHONEMES {
        let limit = phonemes
            .char_indices()
            .nth(MAX_PHONEMES)
            .map_or(phonemes.len(), |(i, _)| i);
        let head = &phonemes[..limit];
        let cut = head
            .rfind(['.', '!', '?', ',', ';', ':'])
            .or_else(|| head.rfind(' '))
            .map_or(limit, |i| i + 1);
        out.push(&phonemes[..cut]);
        phonemes = &phonemes[cut..];
    }
    out.push(phonemes);
    out
}

impl Speaker {
    /// `id` is `kokoro:<voice>` or `piper:<voice>`. Its files must be installed.
    pub fn load(id: &str) -> Result<Self, String> {
        let missing = || format!("The voice {id} is not downloaded yet.");
        let (engine, name) = id
            .split_once(':')
            .ok_or_else(|| format!("Bad voice id {id}"))?;
        if !name
            .chars()
            .all(|c| c.is_alphanumeric() || "_-".contains(c))
        {
            return Err(format!("Bad voice id {id}"));
        }
        let dir = data_dir();
        let loaded = match engine {
            "piper" => {
                let model = dir.join("piper").join(format!("{name}.onnx"));
                if !model.is_file() {
                    return Err(missing());
                }
                Loaded::Piper(Box::new(Piper::load(&model)?))
            }
            "kokoro" => {
                let pack = dir.join("voices").join(format!("{name}.bin"));
                if !pack.is_file() || !dir.join("model.onnx").is_file() {
                    return Err(missing());
                }
                let phonemizer = match name.chars().next() {
                    Some('a' | 'b') => None,
                    Some('e') => Some(Phonemizer::Espeak("es")),
                    Some('f') => Some(Phonemizer::Espeak("fr-fr")),
                    Some('h') => Some(Phonemizer::Espeak("hi")),
                    Some('i') => Some(Phonemizer::Espeak("it")),
                    Some('p') => Some(Phonemizer::Espeak("pt-br")),
                    Some('j') => Some(Phonemizer::Japanese(Box::new(g2p::ja::Japanese::new()?))),
                    Some('z') => Some(Phonemizer::Chinese(Box::new(g2p::zh::Chinese::new()))),
                    _ => return Err(format!("Unknown language for voice {id}")),
                };
                match phonemizer {
                    None => Loaded::English(
                        Box::new(Kokoro::new(
                            kokoro_model()?,
                            dir.join("voices"),
                            OovFallback::Neural,
                        )),
                        name.parse().map_err(text_of)?,
                    ),
                    Some(phonemizer) => Loaded::Kokoro(
                        Box::new(kokoro_model()?),
                        Box::new(Voice::from_file(&pack).map_err(text_of)?),
                        phonemizer,
                    ),
                }
            }
            _ => return Err(format!("Unknown engine {engine}")),
        };
        Ok(Self {
            id: id.to_owned(),
            loaded,
        })
    }

    pub fn rate(&self) -> u32 {
        match &self.loaded {
            Loaded::Piper(piper) => piper.config.audio.sample_rate,
            _ => SAMPLE_RATE,
        }
    }

    /// The phonemes a non-English voice speaks, and how many it has no sound for.
    pub fn phonemes(&self, text: &str) -> Result<Option<String>, String> {
        Ok(match &self.loaded {
            Loaded::Kokoro(_, _, phonemizer) => Some(match phonemizer {
                Phonemizer::Espeak(voice) => g2p::espeak::kokoro(text, voice)?,
                Phonemizer::Japanese(ja) => ja.phonemize(text)?,
                Phonemizer::Chinese(zh) => zh.phonemize(text),
            }),
            _ => None,
        })
    }

    /// Speaks one sentence. `speed` is 0.5 to 2.
    pub fn speak(&mut self, text: &str, speed: f32) -> Result<Audio, String> {
        let rate = self.rate();
        if !text.chars().any(char::is_alphanumeric) {
            return Ok(Audio {
                samples: Vec::new(),
                rate,
            });
        }
        let phonemes = self.phonemes(text)?;
        let samples = match &mut self.loaded {
            Loaded::English(kokoro, blend) => {
                kokoro.speak_raw(text, blend, 1.0).map_err(text_of)?
            }
            Loaded::Kokoro(model, voice, _) => {
                let mut samples = Vec::new();
                for piece in pieces(phonemes.as_deref().unwrap_or_default()) {
                    samples.extend(model.synthesize(piece, voice, 1.0).map_err(text_of)?);
                }
                samples
            }
            Loaded::Piper(piper) => piper.speak(text)?,
        };
        let samples = post::normalize_peak(
            post::trim_silence(&samples, post::TRIM_THRESHOLD),
            post::PEAK,
        );
        Ok(Audio {
            samples: tempo::stretch(&samples, rate, speed),
            rate,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_phonemes_are_cut_at_punctuation() {
        let text = "abcde, ".repeat(100);
        let parts = pieces(&text);
        assert!(parts.len() > 1 && parts.iter().all(|p| p.chars().count() <= MAX_PHONEMES));
        assert_eq!(parts.concat(), text);
    }
}
