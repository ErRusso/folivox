//! Japanese: readings from jpreprocess (OpenJTalk in Rust), then the kana
//! table of `misaki.cutlet`, which Kokoro v1.0 was trained with.

use jpreprocess::{
    DefaultTokenizer, JPreprocess, JPreprocessConfig, SystemDictionaryConfig,
    kind::JPreprocessDictionaryKind,
};

pub struct Japanese(JPreprocess<DefaultTokenizer>);

fn single(kana: char) -> Option<&'static str> {
    const TABLE: &str = "ぁa あa ぃi いi ぅɯ うɯ ぇe えe ぉo おo かka がɡa きkʲi ぎɡʲi くkɯ ぐɡɯ けke げɡe こko ごɡo \
        さsa ざʣa しɕi じʥi すsɨ ずzɨ せse ぜʣe そso ぞʣo たta だda ちʨi ぢʥi つʦɨ づzɨ てte でde とto どdo なna にɲi ぬnɯ ねne のno \
        はha ばba ぱpa ひçi びbʲi ぴpʲi ふɸɯ ぶbɯ ぷpɯ へhe べbe ぺpe ほho ぼbo ぽpo まma みmʲi むmɯ めme もmo \
        ゃja やja ゅjɯ ゆjɯ ょjo よjo らɾa りɾʲi るɾɯ れɾe ろɾo ゎβa わβa ゐi ゑe をo ゔvɯ ゕka ゖke";
    TABLE.split_whitespace().find_map(|entry| {
        let mut chars = entry.chars();
        (chars.next() == Some(kana)).then_some(chars.as_str())
    })
}

fn pair(a: char, b: char) -> Option<&'static str> {
    const TABLE: &str = "いぇje うぃβi うぇβe うぉβo きぇkʲe きゃkʲa きゅkʲɨ きょkʲo ぎゃɡʲa ぎゅɡʲɨ ぎょɡʲo くぁkᵝa くぃkᵝi くぇkᵝe \
        くぉkᵝo ぐぁɡᵝa ぐぃɡᵝi ぐぇɡᵝe ぐぉɡᵝo しぇɕe しゃɕa しゅɕɨ しょɕo じぇʥe じゃʥa じゅʥɨ じょʥo ちぇʨe ちゃʨa ちゅʨɨ ちょʨo \
        ぢゃʥa ぢゅʥɨ ぢょʥo つぁʦa つぃʦʲi つぇʦe つぉʦo てぃtʲi てゅtʲɨ でぃdʲi でゅdʲɨ とぅtɯ どぅdɯ にぇɲe にゃɲa にゅɲɨ にょɲo \
        ひぇçe ひゃça ひゅçɨ ひょço びゃbʲa びゅbʲɨ びょbʲo ぴゃpʲa ぴゅpʲɨ ぴょpʲo ふぁɸa ふぃɸʲi ふぇɸe ふぉɸo ふゅɸʲɨ ふょɸʲo \
        みゃmʲa みゅmʲɨ みょmʲo りゃɾʲa りゅɾʲɨ りょɾʲo ゔぁva ゔぃvʲi ゔぇve ゔぉvo ゔゅbʲɨ ゔょbʲo";
    TABLE.split_whitespace().find_map(|entry| {
        let mut chars = entry.chars();
        (chars.next() == Some(a) && chars.next() == Some(b)).then_some(chars.as_str())
    })
}

fn hiragana(c: char) -> char {
    match c {
        'ァ'..='ヶ' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
        _ => c,
    }
}

/// One word's reading (hiragana) as phonemes. ん depends on the sound that
/// follows it inside the word, as in cutlet.
fn word(reading: &[char]) -> String {
    let mut out = String::new();
    for (i, &kana) in reading.iter().enumerate() {
        let previous = i.checked_sub(1).map(|p| reading[p]);
        let following = reading.get(i + 1).copied();
        let small = |c: char| "ゃゅょぁぃぅぇぉ".contains(c);
        if let Some(sound) = previous.and_then(|p| pair(p, kana)) {
            out.push_str(sound);
        } else if following.is_some_and(|n| pair(kana, n).is_some()) || small(kana) {
        } else if let Some(vowel) = following.filter(|&n| small(n)) {
            let mut head: String = single(kana).unwrap_or_default().to_owned();
            head.pop();
            out.push_str(&head);
            out.push_str(single(vowel).unwrap_or_default());
        } else if kana == 'ー' {
            out.push('ː');
        } else if kana == 'っ' {
            out.push('ʔ');
        } else if kana == 'ん' {
            let sound = following.and_then(single).unwrap_or_default();
            out.push(match sound.chars().next() {
                Some('m' | 'p' | 'b') => 'm',
                Some('k' | 'ɡ') => 'ŋ',
                Some('ɲ' | 'ʨ' | 'ʥ') => 'ɲ',
                Some('n' | 't' | 'd' | 'ɾ' | 'z') => 'n',
                _ => 'ɴ',
            });
        } else {
            out.push_str(single(kana).unwrap_or_default());
        }
    }
    out
}

fn punctuation(c: char) -> Option<char> {
    Some(match c {
        '。' | '．' | '.' => '.',
        '、' | '，' | ',' => ',',
        '？' | '?' => '?',
        '！' | '!' => '!',
        '「' | '『' | '«' => '“',
        '」' | '』' | '»' => '”',
        '：' | ':' => ':',
        '；' | ';' => ';',
        '（' | '《' | '(' => '(',
        '）' | '》' | ')' => ')',
        '〜' | '～' | '—' | '―' => '—',
        '…' => '…',
        _ => return None,
    })
}

impl Japanese {
    pub fn new() -> Result<Self, String> {
        let config = JPreprocessConfig {
            dictionary: SystemDictionaryConfig::Bundled(JPreprocessDictionaryKind::NaistJdic),
            user_dictionary: None,
        };
        #[allow(deprecated)]
        JPreprocess::from_config(config)
            .map(Self)
            .map_err(|e| e.to_string())
    }

    pub fn phonemize(&self, text: &str) -> Result<String, String> {
        let mut njd = self.0.text_to_njd(text).map_err(|e| e.to_string())?;
        njd.preprocess();
        // cutlet writes the past ending and the parts of a number as one word.
        let numeral = |s: &str| {
            !s.is_empty()
                && s.chars().all(|c| {
                    "0123456789０１２３４５６７８９一二三四五六七八九十百千万億".contains(c)
                })
        };
        let mut previous_surface = String::new();
        let mut words: Vec<(Vec<char>, String)> = Vec::new();
        for node in &njd.nodes {
            let punct: String = node.get_string().chars().filter_map(punctuation).collect();
            let reading: Vec<char> = node
                .get_pron()
                .to_pure_string()
                .chars()
                .map(hiragana)
                .collect();
            let surface = node.get_string();
            let joins = node.get_chain_flag() == Some(true)
                && (surface == "た" || numeral(surface) && numeral(&previous_surface));
            previous_surface = surface.to_owned();
            match words.last_mut() {
                Some((previous, p)) if joins && punct.is_empty() && p.is_empty() => {
                    previous.extend(reading);
                }
                _ => words.push((reading, punct)),
            }
        }
        let mut out = String::new();
        for (reading, punct) in &words {
            if !punct.is_empty() {
                if punct != "“" && punct != "(" {
                    out.truncate(out.trim_end().len());
                }
                out.push_str(punct);
                if punct != "“" && punct != "(" {
                    out.push(' ');
                }
                continue;
            }
            let sounds = word(reading);
            if sounds.starts_with('ʔ') {
                out.truncate(out.trim_end().len());
            }
            if !sounds.is_empty() {
                out.push_str(&sounds);
                out.push(' ');
            }
        }
        // As cutlet: no space after a small tsu.
        Ok(out
            .trim()
            .replace("ʔ ", "ʔ")
            .replace('(', "«")
            .replace(')', "»"))
    }
}
