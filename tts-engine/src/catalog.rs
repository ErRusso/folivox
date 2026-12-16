//! The voices that can be downloaded (data/voices.json, pinned revisions).

use std::path::Path;
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::emit;
use crate::synth::data_dir;

const MODEL_URL: &str = "https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/1939ad2a8e416c0acfeecc08a694d14ef25f2231/onnx/model.onnx";
const MODEL_SIZE: u64 = 325_532_232;
const MODEL_SHA256: &str = "8fbea51ea711f2af382e88c833d9e288c6dc82ce5e98421ea61c058ce21a34cb";

#[derive(Deserialize, Clone)]
struct File {
    url: String,
    path: String,
    size: u64,
    md5: Option<String>,
    sha256: Option<String>,
}

#[derive(Deserialize)]
struct Voice {
    id: String,
    lang: String,
    language: String,
    label: String,
    files: Vec<File>,
}

#[derive(Serialize)]
struct Entry<'a> {
    id: &'a str,
    lang: &'a str,
    language: &'a str,
    label: &'a str,
    installed: bool,
    /// Bytes still to download.
    size: u64,
}

fn voices() -> Vec<Voice> {
    serde_json::from_str(include_str!("../data/voices.json"))
        .expect("embedded catalog is valid JSON")
}

fn files(voice: &Voice) -> Vec<File> {
    let mut files = voice.files.clone();
    if voice.id.starts_with("kokoro:") {
        files.push(File {
            url: MODEL_URL.into(),
            path: "model.onnx".into(),
            size: MODEL_SIZE,
            md5: None,
            sha256: Some(MODEL_SHA256.into()),
        });
    }
    files
}

fn present(dir: &Path, file: &File) -> bool {
    std::fs::metadata(dir.join(&file.path)).is_ok_and(|m| m.len() == file.size)
}

pub fn list() {
    let dir = data_dir();
    let voices = voices();
    let entries: Vec<Entry> = voices
        .iter()
        .map(|voice| {
            let size = files(voice)
                .iter()
                .filter(|f| !present(&dir, f))
                .map(|f| f.size)
                .sum();
            Entry {
                id: &voice.id,
                lang: &voice.lang,
                language: &voice.language,
                label: &voice.label,
                installed: size == 0,
                size,
            }
        })
        .collect();
    println!(
        "{}",
        serde_json::to_string(&entries).expect("entries serialize")
    );
}

fn checksum(program: &str, path: &Path) -> Result<String, String> {
    let out = Command::new(program)
        .arg(path)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_owned())
}

pub fn install(id: &str) -> Result<(), String> {
    let voices = voices();
    let voice = voices
        .iter()
        .find(|v| v.id == id)
        .ok_or_else(|| format!("Unknown voice {id}"))?;
    let dir = data_dir();
    let missing: Vec<File> = files(voice)
        .into_iter()
        .filter(|f| !present(&dir, f))
        .collect();
    let total: u64 = missing.iter().map(|f| f.size).sum();
    let mut done = 0;
    for file in &missing {
        let target = dir.join(&file.path);
        std::fs::create_dir_all(target.parent().expect("file has a parent"))
            .map_err(|e| e.to_string())?;
        let part = target.with_extension("part");
        let mut curl = Command::new("curl")
            .args(["-fsSL", "--retry", "3", "-o"])
            .arg(&part)
            .arg(&file.url)
            .spawn()
            .map_err(|e| format!("curl: {e}"))?;
        let status = loop {
            if let Some(status) = curl.try_wait().map_err(|e| e.to_string())? {
                break status;
            }
            let got = std::fs::metadata(&part).map_or(0, |m| m.len());
            emit(json!({"event": "progress", "done": done + got, "total": total}));
            sleep(Duration::from_millis(300));
        };
        if !status.success() {
            return Err(format!("Download failed: {}", file.path));
        }
        let good = match (&file.sha256, &file.md5) {
            (Some(sum), _) => checksum("sha256sum", &part)? == *sum,
            (None, Some(sum)) => checksum("md5sum", &part)? == *sum,
            (None, None) => std::fs::metadata(&part).is_ok_and(|m| m.len() == file.size),
        };
        if !good {
            let _ = std::fs::remove_file(&part);
            return Err(format!(
                "The download of {} is damaged. Try again.",
                file.path
            ));
        }
        std::fs::rename(&part, &target).map_err(|e| e.to_string())?;
        done += file.size;
    }
    Ok(())
}
