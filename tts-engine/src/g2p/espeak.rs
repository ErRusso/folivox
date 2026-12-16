//! Phonemes from eSpeak NG. eSpeak drops punctuation, so each clause goes
//! through it alone and its punctuation is put back, as `phonemizer` does.

use std::io::Write;
use std::process::{Command, Stdio};

const PUNCT: &str = ";:,.!?¡¿—…\"«»“”()。、，！？：；।";

fn run(clause: &str, voice: &str, tie: bool) -> Result<String, String> {
    let mut command = Command::new("espeak-ng");
    command.args(["-q", "--ipa", "-b", "1", "-v", voice]);
    if tie {
        command.arg("--tie=^");
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot run espeak-ng: {e}"))?;
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(clause.as_bytes())
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "espeak-ng: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(strip_language_flags(&String::from_utf8_lossy(&out.stdout)))
}

/// Removes markers such as `(en)` that eSpeak adds around foreign words.
fn strip_language_flags(ipa: &str) -> String {
    let mut out = String::new();
    let mut flag = false;
    for c in ipa.chars() {
        match c {
            '(' => flag = true,
            ')' => flag = false,
            _ if !flag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Phonemes of `text` in eSpeak voice `voice`, with punctuation kept.
pub fn phonemize(text: &str, voice: &str, tie: bool) -> Result<String, String> {
    let mut out = String::new();
    let mut clause = String::new();
    for c in text.chars().chain(std::iter::once('\n')) {
        if !PUNCT.contains(c) && c != '\n' {
            clause.push(c);
            continue;
        }
        if clause.chars().any(char::is_alphanumeric) {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            out.push_str(&run(&clause, voice, tie)?);
        }
        clause.clear();
        if c != '\n' {
            out.push(match c {
                '。' | '।' => '.',
                '、' | '，' => ',',
                '！' => '!',
                '？' => '?',
                '：' => ':',
                '；' => ';',
                other => other,
            });
        }
    }
    Ok(out.trim().to_owned())
}

/// The changes `misaki.espeak.EspeakG2P` makes for Kokoro v1.0.
pub fn kokoro(text: &str, voice: &str) -> Result<String, String> {
    let text = text.replace(['«', '“'], "\"").replace(['»', '”'], "\"");
    let mut ps = phonemize(&text, voice, true)?;
    for (old, new) in [
        ("a^ɪ", "I"),
        ("a^ʊ", "W"),
        ("d^z", "ʣ"),
        ("d^ʒ", "ʤ"),
        ("e^ɪ", "A"),
        ("o^ʊ", "O"),
        ("s^s", "S"),
        ("t^s", "ʦ"),
        ("t^ʃ", "ʧ"),
        ("ə^ʊ", "Q"),
        ("ɔ^ɪ", "Y"),
    ] {
        ps = ps.replace(old, new);
    }
    Ok(ps.replace(['^', '-'], ""))
}
