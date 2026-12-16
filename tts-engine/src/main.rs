//! Voice engine of Folivox. It reads one JSON command per line on stdin
//! and writes one JSON event per line on stdout.
//!
//! in:  {"cmd":"speak","id":1,"ssml":"<speak>..."} {"cmd":"stop"} {"cmd":"rate","value":-100..100}
//! out: {"event":"mark","id":1,"mark":"0"} {"event":"end","id":1} {"event":"error","id":1,"message":"..."}
//!
//! `folivox-tts --wav OUT.wav "text"` writes a file instead, to test the voice.

mod catalog;
mod g2p;
mod ssml;
mod synth;
mod tempo;

use std::io::{BufRead, Write};
use std::num::NonZero;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::synth::{Audio, Speaker};

/// Silence after each sentence, because synthesis trims the edges.
const GAP_SECONDS: f32 = 0.25;

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase")]
enum Command {
    Speak {
        id: u64,
        ssml: String,
        voice: String,
        speed: f32,
    },
    Stop,
}

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "lowercase")]
enum Event<'a> {
    Mark { id: u64, mark: &'a str },
    End { id: u64 },
    Error { id: u64, message: &'a str },
}

struct Job {
    generation: u64,
    ssml: String,
    voice: String,
    speed: f32,
}

enum Message {
    Command(Command),
    Audio {
        generation: u64,
        mark: Option<String>,
        audio: Audio,
    },
    Done {
        generation: u64,
    },
    Failed {
        generation: u64,
        message: String,
    },
    Quit,
}

fn synthesize(jobs: Receiver<Job>, out: Sender<Message>, current: Arc<AtomicU64>) {
    // The voice stays loaded until another one is asked for.
    let mut speaker: Option<Speaker> = None;
    for job in jobs {
        let generation = job.generation;
        let result = (|| {
            if current.load(Ordering::SeqCst) != generation {
                return Ok(());
            }
            if speaker.as_ref().is_none_or(|s| s.id != job.voice) {
                speaker = None;
                speaker = Some(Speaker::load(&job.voice)?);
            }
            let speaker = speaker.as_mut().expect("loaded above");
            let speed = job.speed.clamp(0.5, 2.0);
            for segment in ssml::segments(&job.ssml).map_err(|e| e.to_string())? {
                if current.load(Ordering::SeqCst) != generation {
                    break;
                }
                let mut audio = speaker.speak(&segment.text, speed)?;
                let gap = (audio.rate as f32 * GAP_SECONDS / speed) as usize;
                audio.samples.resize(audio.samples.len() + gap, 0.0);
                let _ = out.send(Message::Audio {
                    generation,
                    mark: segment.mark,
                    audio,
                });
            }
            Ok::<_, String>(())
        })();
        let _ = out.send(match result {
            Ok(()) => Message::Done { generation },
            Err(message) => Message::Failed {
                generation,
                message,
            },
        });
    }
}

/// Writes one JSON line on stdout.
fn emit(event: impl Serialize) {
    let mut out = std::io::stdout().lock();
    if serde_json::to_writer(&mut out, &event).is_ok() {
        let _ = writeln!(out);
        let _ = out.flush();
    }
}

/// The utterance that plays now.
struct Utterance {
    id: u64,
    player: Player,
    /// Marks of the queued buffers that have not started yet, oldest first.
    marks: std::collections::VecDeque<Option<String>>,
    started: usize,
    queued: usize,
    synthesized: bool,
}

impl Utterance {
    /// Reports the marks of buffers that started. Returns true at the end.
    fn poll(&mut self) -> bool {
        let playing = self.player.len();
        let started = if playing == 0 {
            self.queued
        } else {
            self.queued - playing + 1
        };
        while self.started < started {
            if let Some(Some(mark)) = self.marks.pop_front() {
                emit(Event::Mark {
                    id: self.id,
                    mark: &mark,
                });
            }
            self.started += 1;
        }
        self.synthesized && playing == 0
    }
}

fn serve() {
    let (tx, rx) = channel();
    let (job_tx, job_rx) = channel();
    let current = Arc::new(AtomicU64::new(0));
    thread::spawn({
        let (tx, current) = (tx.clone(), current.clone());
        move || synthesize(job_rx, tx, current)
    });
    thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            match serde_json::from_str(&line) {
                Ok(command) => drop(tx.send(Message::Command(command))),
                Err(e) => eprintln!("folivox-tts: bad command: {e}"),
            }
        }
        let _ = tx.send(Message::Quit);
    });

    let mut sink: Option<MixerDeviceSink> = None;
    let mut utterance: Option<Utterance> = None;
    loop {
        let message = match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(message) => Some(message),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let generation_now = current.load(Ordering::SeqCst);
        match message {
            Some(Message::Command(Command::Speak {
                id,
                ssml,
                voice,
                speed,
            })) => {
                utterance = None;
                let generation = current.fetch_add(1, Ordering::SeqCst) + 1;
                if sink.is_none() {
                    match DeviceSinkBuilder::open_default_sink() {
                        Ok(mut device) => {
                            device.log_on_drop(false);
                            sink = Some(device);
                        }
                        Err(e) => {
                            emit(Event::Error {
                                id,
                                message: &format!("No audio output: {e}"),
                            });
                            continue;
                        }
                    }
                }
                let Some(device) = &sink else { continue };
                utterance = Some(Utterance {
                    id,
                    player: Player::connect_new(device.mixer()),
                    marks: Default::default(),
                    started: 0,
                    queued: 0,
                    synthesized: false,
                });
                let _ = job_tx.send(Job {
                    generation,
                    ssml,
                    voice,
                    speed,
                });
            }
            Some(Message::Command(Command::Stop)) => {
                current.fetch_add(1, Ordering::SeqCst);
                // Dropping the player stops its sound.
                utterance = None;
            }
            Some(Message::Audio {
                generation,
                mark,
                audio,
            }) if generation == generation_now => {
                if let Some(u) = &mut utterance {
                    let rate = NonZero::new(audio.rate).expect("sample rate is not zero");
                    u.player
                        .append(SamplesBuffer::new(NonZero::<u16>::MIN, rate, audio.samples));
                    u.marks.push_back(mark);
                    u.queued += 1;
                }
            }
            Some(Message::Done { generation }) if generation == generation_now => {
                if let Some(u) = &mut utterance {
                    u.synthesized = true;
                }
            }
            Some(Message::Failed {
                generation,
                message,
            }) if generation == generation_now => {
                if let Some(u) = utterance.take() {
                    emit(Event::Error {
                        id: u.id,
                        message: &message,
                    });
                }
            }
            Some(Message::Quit) => break,
            _ => {}
        }
        if utterance.as_mut().is_some_and(Utterance::poll) {
            if let Some(u) = utterance.take() {
                emit(Event::End { id: u.id });
            }
        }
    }
}

fn write_wav(voice: &str, path: &str, text: &str) -> Result<(), String> {
    let mut speaker = Speaker::load(voice)?;
    if let Some(phonemes) = speaker.phonemes(text)? {
        eprintln!("phonemes: {phonemes}");
    }
    let audio = speaker.speak(text, 1.0)?;
    let size = audio.samples.len() as u32 * 2;
    let mut wav = [b"RIFF".as_slice(), &(36 + size).to_le_bytes(), b"WAVEfmt "].concat();
    wav.extend(16u32.to_le_bytes());
    wav.extend([1u16, 1].iter().flat_map(|v| v.to_le_bytes()));
    wav.extend(
        [audio.rate, audio.rate * 2]
            .iter()
            .flat_map(|v| v.to_le_bytes()),
    );
    wav.extend([2u16, 16].iter().flat_map(|v| v.to_le_bytes()));
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    wav.extend(
        audio
            .samples
            .iter()
            .flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()),
    );
    std::fs::write(path, wav).map_err(|e| e.to_string())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => {
            serve();
            return;
        }
        ["catalog"] => {
            catalog::list();
            return;
        }
        ["install", voice] => catalog::install(voice),
        ["wav", voice, path, text] => write_wav(voice, path, text),
        _ => Err("usage: folivox-tts [catalog | install VOICE | wav VOICE OUT.wav TEXT]".into()),
    };
    match result {
        Ok(()) => emit(json!({"event": "end"})),
        Err(message) => {
            emit(json!({"event": "error", "message": message}));
            std::process::exit(1);
        }
    }
}
