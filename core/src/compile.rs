//! 把文字詞庫（data/lexicon.txt、data/bigrams.txt、data/english.txt）編成 [`crate::data`] 的二進位格式。

use std::collections::{BTreeMap, BTreeSet};

use crate::data::*;
use crate::syllable::{join, parse_reading, Syl};

/// 只多一個這類虛詞的詞（「今天的」「好像是」）不值得推薦補完。
const PARTICLES: &str = "的是了在也都就和與而";

fn push_u24(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes()[..3]);
}

struct Lexicon {
    index: Vec<u8>,
    groups: Vec<u8>,
    chars: Vec<u8>,
    scores: Vec<u8>,
    prefix: Vec<u8>,
    complete: Vec<u8>,
}

fn compile_lexicon(text: &str) -> Result<Lexicon, String> {
    // 讀音 → 詞（維持檔案裡由高分到低分的順序）
    let mut groups: BTreeMap<Vec<Syl>, Vec<(&str, u32)>> = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let bad = || format!("lexicon 第 {} 行格式不符：{line}", n + 1);
        let mut parts = line.split(' ');
        let (Some(reading), Some(word), Some(value), None) = (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(bad());
        };
        let reading = parse_reading(reading).ok_or_else(bad)?;
        let value: f64 = value.parse().map_err(|_| bad())?;
        let magnitude = (-value * SCORE_SCALE).round();
        if magnitude < 0.0 || magnitude > u32::MAX as f64 || -(magnitude / SCORE_SCALE) != value {
            return Err(bad());
        }
        // 詞的字數要等於音節數，執行時才能直接算出每個詞的位置
        if reading.len() > 127 || word.chars().count() != reading.len() {
            return Err(bad());
        }
        groups.entry(reading).or_default().push((word, magnitude as u32));
    }

    let entries = || groups.values().flatten();
    let chars: BTreeSet<char> = entries().flat_map(|(word, _)| word.chars()).collect();
    let scores: BTreeSet<u32> = entries().map(|&(_, magnitude)| magnitude).collect();
    if chars.len() > 1 << 16 || scores.len() > 1 << 16 {
        return Err("字或分數的種類太多，編號放不進 16 位元".into());
    }
    let char_index: BTreeMap<char, u16> = chars.iter().enumerate().map(|(i, &c)| (c, i as u16)).collect();
    let score_index: BTreeMap<u32, u16> = scores.iter().enumerate().map(|(i, &s)| (s, i as u16)).collect();

    let mut out = Lexicon { index: vec![], groups: vec![], chars: vec![], scores: vec![], prefix: vec![], complete: vec![] };
    for &c in &chars {
        push_u24(&mut out.chars, c as u32);
    }
    for &magnitude in &scores {
        out.scores.extend_from_slice(&magnitude.to_le_bytes());
    }

    let mut prefix_best: BTreeMap<u16, u32> = BTreeMap::new();
    let mut completable: Vec<(&str, u32)> = vec![];
    for (n, (reading, words)) in groups.iter().enumerate() {
        let offset = out.groups.len();
        if words.len() > 255 || offset >= 1 << 24 {
            return Err(format!("讀音 {} 的詞太多，或詞庫太大", join(reading)));
        }
        if n % LEX_BLOCK == 0 {
            out.index.extend_from_slice(&(offset as u32).to_le_bytes());
        }
        out.groups.push(reading.len() as u8);
        out.groups.push(words.len() as u8);
        for syl in reading {
            out.groups.extend_from_slice(&syl.0.to_le_bytes());
        }
        for (ordinal, &(word, magnitude)) in words.iter().enumerate() {
            let last = word.chars().next_back().unwrap_or(' ');
            if reading.len() >= 3 && !PARTICLES.contains(last) {
                completable.push((word, (offset as u32) << 8 | ordinal as u32));
            }
            out.groups.extend_from_slice(&score_index[&magnitude].to_le_bytes());
            for c in word.chars() {
                out.groups.extend_from_slice(&char_index[&c].to_le_bytes());
            }
        }

        // 單一音節的常用字：記下它每個注音前綴的最高分
        if let ([syl], Some(&(_, best))) = (reading.as_slice(), words.first()) {
            if (best as f64) < 8.0 * SCORE_SCALE {
                let mut prefix = Syl(0);
                for symbol in syl.symbols() {
                    prefix = prefix.push(symbol).ok_or("音節編碼錯誤")?;
                    let slot = prefix_best.entry(prefix.0).or_insert(best);
                    *slot = (*slot).min(best);
                }
            }
        }
    }
    for (code, magnitude) in prefix_best {
        out.prefix.extend_from_slice(&code.to_le_bytes());
        out.prefix.extend_from_slice(&magnitude.to_le_bytes());
    }
    completable.sort_by_key(|&(word, _)| word);
    for (_, position) in completable {
        out.complete.extend_from_slice(&position.to_le_bytes());
    }
    Ok(out)
}

/// 每行是前一個詞，後面接著「下一個詞:加分 × 100」。
fn compile_context(text: &str) -> Result<(Vec<u8>, Vec<u8>), String> {
    let mut pairs: BTreeMap<u32, u8> = BTreeMap::new();
    for line in text.lines().filter(|l| !l.starts_with("//") && !l.is_empty()) {
        let mut parts = line.split(' ');
        let before = word_code(parts.next().unwrap_or_default());
        for part in parts {
            let bad = || format!("bigrams 格式不符：{part}");
            let (after, gain) = part.rsplit_once(':').ok_or_else(bad)?;
            let gain: f64 = gain.parse().map_err(|_| bad())?;
            let value = (gain / 100.0 * CTX_SCALE).round().clamp(0.0, 255.0) as u8;
            pairs.entry(pair_code(before, word_code(after))).and_modify(|v| *v = value.max(*v)).or_insert(value);
        }
    }
    let (mut index, mut out) = (vec![], vec![]);
    let mut entries = pairs.iter().peekable();
    for bucket in 0..=1u32 << 16 {
        index.extend_from_slice(&(out.len() as u32 / 3).to_le_bytes());
        while let Some((code, value)) = entries.next_if(|(code, _)| *code >> 16 == bucket) {
            out.extend_from_slice(&(*code as u16).to_le_bytes());
            out.push(*value);
        }
    }
    Ok((index, out))
}

struct English {
    index: Vec<u8>,
    words: Vec<u8>,
    zipf: Vec<u8>,
    short: Vec<u8>,
}

fn compile_english(text: &str) -> Result<English, String> {
    // 檔案依字頻由高到低排列，行號就是名次
    let mut words: Vec<(&str, u32)> = vec![];
    let mut out = English { index: vec![], words: vec![], zipf: vec![], short: vec![] };
    let mut last = u16::MAX;
    let mut common = 0;
    for line in text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let bad = || format!("english 格式不符：{line}");
        let (word, zipf) = line.split_once(' ').ok_or_else(bad)?;
        let centi = (zipf.parse::<f64>().map_err(|_| bad())? * 100.0).round() as u16;
        let valid = !word.is_empty() && word.len() <= 255 && word.bytes().all(|b| b.is_ascii_lowercase() || b == b'\'' || b == b'-');
        if !valid || centi > last || words.len() >= 1 << 24 {
            return Err(bad());
        }
        let rank = words.len() as u32;
        if centi != last {
            out.zipf.extend_from_slice(&rank.to_le_bytes());
            out.zipf.extend_from_slice(&centi.to_le_bytes());
            last = centi;
        }
        if centi >= COMMON_ZIPF {
            common = rank + 1;
        }
        words.push((word, rank));
    }

    words.sort();
    // 一、兩個字母的前綴 →（名次、排序後第幾個）最好的常用字
    let mut short = vec![(NONE, NONE); 26 + 26 * 26];
    let mut previous: &[u8] = &[];
    for (n, &(word, rank)) in words.iter().enumerate() {
        let bytes = word.as_bytes();
        let mut shared = 0;
        if n % ENG_BLOCK == 0 {
            out.index.extend_from_slice(&(out.words.len() as u32).to_le_bytes());
        } else {
            shared = bytes.iter().zip(previous).take(15).take_while(|(a, b)| a == b).count();
        }
        let rest = &bytes[shared..];
        out.words.push((shared as u8) << 4 | rest.len().min(15) as u8);
        if rest.len() >= 15 {
            out.words.push(rest.len() as u8);
        }
        out.words.extend_from_slice(rest);
        push_u24(&mut out.words, rank);
        previous = bytes;

        if rank >= common {
            continue;
        }
        for len in 1..bytes.len().min(3) {
            let prefix = &bytes[..len];
            if !prefix.iter().all(u8::is_ascii_lowercase) {
                break;
            }
            let slot = match prefix {
                [a] => (a - b'a') as usize,
                _ => 26 + (prefix[0] - b'a') as usize * 26 + (prefix[1] - b'a') as usize,
            };
            if rank < short[slot].0 {
                short[slot] = (rank, n as u32);
            }
        }
    }
    for (_, position) in short {
        out.short.extend_from_slice(&position.to_le_bytes());
    }
    Ok(out)
}

/// 文字詞庫 → 詞庫檔的內容。
pub fn compile(lexicon: &str, bigrams: &str, english: &str) -> Result<Vec<u8>, String> {
    let lexicon = compile_lexicon(lexicon)?;
    let (context_index, context_pairs) = compile_context(bigrams)?;
    let english = compile_english(english)?;
    let mut sections: [Vec<u8>; SECTIONS] = Default::default();
    sections[LEX_INDEX] = lexicon.index;
    sections[LEX_GROUPS] = lexicon.groups;
    sections[LEX_CHARS] = lexicon.chars;
    sections[LEX_SCORES] = lexicon.scores;
    sections[LEX_PREFIX] = lexicon.prefix;
    sections[LEX_COMPLETE] = lexicon.complete;
    sections[ENG_INDEX] = english.index;
    sections[ENG_WORDS] = english.words;
    sections[ENG_ZIPF] = english.zipf;
    sections[ENG_SHORT] = english.short;
    sections[CTX_INDEX] = context_index;
    sections[CTX_PAIRS] = context_pairs;

    let mut out = MAGIC.to_vec();
    let mut offset = 4 + SECTIONS * 8;
    for section in &sections {
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        out.extend_from_slice(&(section.len() as u32).to_le_bytes());
        offset += section.len();
    }
    if offset > u32::MAX as usize {
        return Err("詞庫太大".into());
    }
    for section in &sections {
        out.extend_from_slice(section);
    }
    Ok(out)
}
