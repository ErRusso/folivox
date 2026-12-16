//! Mandarin: a port of `misaki.zh.ZHG2P.legacy_call`, which Kokoro v1.0 was
//! trained with (jieba words, pinyin, then misaki's pinyin-to-IPA table).
//! Characters with several readings get their most common one.

use jieba_rs::Jieba;
use pinyin::ToPinyin;

pub struct Chinese(Jieba);

const ARROWS: [&str; 6] = ["", "→", "↗", "↓", "↘", ""];

/// IPA of one syllable written without tone, plus its tone 1..=5.
fn syllable(pinyin: &str, tone: usize) -> String {
    let t = ARROWS[tone.min(5)];
    let p = pinyin.replace('v', "ü");
    let special = match p.as_str() {
        "ê" => Some("ɛ0"),
        "er" => Some("ɚ0"),
        "o" => Some("ɔ0"),
        "hm" => Some("hm0"),
        "hng" => Some("hŋ0"),
        "m" => Some("m0"),
        "n" => Some("n0"),
        "ng" => Some("ŋ0"),
        _ => None,
    };
    if let Some(s) = special {
        return s.replace('0', t);
    }
    // Undo the y/w spelling rules.
    let mut s = p.clone();
    if let Some(rest) = p.strip_prefix('y') {
        s = match rest.chars().next() {
            Some('i') => rest.to_owned(),
            Some('u') => format!("ü{}", &rest[1..]),
            _ => format!("i{rest}"),
        };
    } else if let Some(rest) = p.strip_prefix('w') {
        s = if rest.starts_with('u') {
            rest.to_owned()
        } else {
            format!("u{rest}")
        };
    }
    let initials = [
        ("zh", "ꭧ"),
        ("ch", "ꭧʰ"),
        ("sh", "ʂ"),
        ("b", "p"),
        ("p", "pʰ"),
        ("m", "m"),
        ("f", "f"),
        ("d", "t"),
        ("t", "tʰ"),
        ("n", "n"),
        ("l", "l"),
        ("g", "k"),
        ("k", "kʰ"),
        ("h", "x"),
        ("j", "ʨ"),
        ("q", "ʨʰ"),
        ("x", "ɕ"),
        ("r", "ɻ"),
        ("z", "ʦ"),
        ("c", "ʦʰ"),
        ("s", "s"),
    ];
    let (initial, ipa, mut rest) = initials
        .iter()
        .find_map(|(i, ipa)| s.strip_prefix(i).map(|rest| (*i, *ipa, rest.to_owned())))
        .unwrap_or(("", "", s.clone()));
    if matches!(initial, "j" | "q" | "x") && rest.starts_with('u') {
        rest = format!("ü{}", &rest[1..]);
    }
    rest = match rest.as_str() {
        "iu" => "iou".into(),
        "ui" => "uei".into(),
        "un" => "uen".into(),
        _ => rest,
    };
    let last = match (initial, rest.as_str()) {
        ("zh" | "ch" | "sh" | "r", "i") => "ɻ̩0",
        ("z" | "c" | "s", "i") => "ɹ̩0",
        (_, "a") => "a0",
        (_, "ai") => "ai̯0",
        (_, "an") => "a0n",
        (_, "ang") => "a0ŋ",
        (_, "ao") => "au̯0",
        (_, "e") => "ɤ0",
        (_, "ei") => "ei̯0",
        (_, "en") => "ə0n",
        (_, "eng") => "ə0ŋ",
        (_, "i") => "i0",
        (_, "ia") => "ja0",
        (_, "ian") => "jɛ0n",
        (_, "iang") => "ja0ŋ",
        (_, "iao") => "jau̯0",
        (_, "ie") => "je0",
        (_, "in") => "i0n",
        (_, "iou") => "jou̯0",
        (_, "ing") => "i0ŋ",
        (_, "iong") => "jʊ0ŋ",
        (_, "ong") => "ʊ0ŋ",
        (_, "ou") => "ou̯0",
        (_, "u") => "u0",
        (_, "uei") => "wei̯0",
        (_, "ua") => "wa0",
        (_, "uai") => "wai̯0",
        (_, "uan") => "wa0n",
        (_, "uen") => "wə0n",
        (_, "uang") => "wa0ŋ",
        (_, "ueng") => "wə0ŋ",
        (_, "uo" | "o") => "wo0",
        (_, "ü") => "y0",
        (_, "üe") => "ɥe0",
        (_, "üan") => "ɥɛ0n",
        (_, "ün") => "y0n",
        _ => "",
    };
    // As `retone` in misaki: the syllabic consonants become ɨ.
    format!("{ipa}{}", last.replace('0', t))
        .replace("ɻ̩", "ɨ")
        .replace("ɹ̩", "ɨ")
}

/// Splits "hao3" style tone numbers; no number means the neutral tone.
fn numbered(syllable_with_tone: &str) -> String {
    let base = syllable_with_tone.trim_end_matches(|c: char| c.is_ascii_digit());
    let tone = syllable_with_tone[base.len()..].parse().unwrap_or(5);
    syllable(base, tone)
}

/// Integers as Chinese characters, so they are read as numbers.
fn number(digits: &str) -> String {
    const D: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
    let Ok(n) = digits.parse::<u64>() else {
        return digits.to_owned();
    };
    if digits.len() > 12 || (digits.starts_with('0') && digits.len() > 1) {
        return digits
            .chars()
            .filter_map(|c| c.to_digit(10))
            .map(|d| D[d as usize])
            .collect();
    }
    fn group(n: u64) -> String {
        const D: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
        let mut out = String::new();
        let mut zero = false;
        for (unit, name) in [(1000, "千"), (100, "百"), (10, "十"), (1, "")] {
            let d = n / unit % 10;
            if d == 0 {
                zero = !out.is_empty();
                continue;
            }
            if zero {
                out.push('零');
                zero = false;
            }
            out.push(D[d as usize]);
            out.push_str(name);
        }
        out
    }
    if n == 0 {
        return "零".into();
    }
    let mut out = String::new();
    for (unit, name) in [(100_000_000, "亿"), (10_000, "万"), (1, "")] {
        let part = n / unit % 10_000;
        if part == 0 {
            continue;
        }
        if !out.is_empty() && part < 1000 {
            out.push('零');
        }
        out.push_str(&group(part));
        out.push_str(name);
    }
    out.strip_prefix("一十")
        .map(|rest| format!("十{rest}"))
        .unwrap_or(out)
}

impl Chinese {
    pub fn new() -> Self {
        Self(Jieba::new())
    }

    pub fn phonemize(&self, text: &str) -> String {
        let mut spelled = String::new();
        let mut digits = String::new();
        for c in text.chars().chain(std::iter::once('\0')) {
            if c.is_ascii_digit() {
                digits.push(c);
                continue;
            }
            if !digits.is_empty() {
                spelled.push_str(&number(&digits));
                digits.clear();
            }
            match c {
                '\0' => {}
                '、' | '，' => spelled.push_str(", "),
                '。' | '．' => spelled.push_str(". "),
                '！' => spelled.push_str("! "),
                '：' => spelled.push_str(": "),
                '；' => spelled.push_str("; "),
                '？' => spelled.push_str("? "),
                '«' | '《' | '「' | '【' => spelled.push_str(" “"),
                '»' | '》' | '」' | '】' => spelled.push_str("” "),
                '（' => spelled.push_str(" ("),
                '）' => spelled.push_str(") "),
                c => spelled.push(c),
            }
        }
        let mut out = String::new();
        let mut run = String::new();
        let han = |c: char| ('\u{4e00}'..='\u{9fff}').contains(&c);
        for c in spelled.trim().chars().chain(std::iter::once('\0')) {
            if han(c) {
                run.push(c);
                continue;
            }
            if !run.is_empty() {
                let words: Vec<String> = self
                    .0
                    .cut(&run, true)
                    .into_iter()
                    .map(|w| word(w.word))
                    .collect();
                out.push_str(&words.join(" "));
                run.clear();
            }
            if c != '\0' {
                out.push(c);
            }
        }
        out.replace('\u{32f}', "")
    }
}

fn word(word: &str) -> String {
    word.chars()
        .filter_map(|c| c.to_pinyin())
        .map(|p| numbered(p.with_tone_num_end()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_spelled() {
        for (digits, spelled) in [
            ("0", "零"),
            ("15", "十五"),
            ("105", "一百零五"),
            ("2026", "二千零二十六"),
            ("10000", "一万"),
        ] {
            assert_eq!(number(digits), spelled);
        }
    }
}
