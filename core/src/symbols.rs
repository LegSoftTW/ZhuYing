//! 符號與數字在候選窗裡可以換成的寫法。

use crate::engine::{Analysis, Engine};
use crate::model::{Candidate, Key, Language, Segment};

/// 按鍵字元（含 ` 打出的全形符號）→ 候選窗裡列出的符號。
fn variants(c: char) -> Option<&'static [&'static str]> {
    Some(match c {
        // Shift 符號（與 ` 打出的全形符號）
        '<' => &["，", "<", "《", "〈", "＜", "≤"],
        '>' => &["。", ">", "》", "〉", "＞", "≥"],
        // ` 再按 , . 打出的全形符號
        '，' => &["，", ",", "、", "<", "《", "〈"],
        '。' => &["。", ".", "…", "……", ">", "》", "〉"],
        '?' | '？' => &["？", "?"],
        ':' | '：' => &["：", ":"],
        '!' | '！' => &["！", "!"],
        '(' | '（' => &["（", "(", "【", "〔", "［"],
        ')' | '）' => &["）", ")", "】", "〕", "］"],
        '{' | '「' => &["「", "{", "『", "｛"],
        '}' | '」' => &["」", "}", "』", "｝"],
        '~' | '～' => &["～", "~", "〜"],
        '"' => &["\"", "“", "”", "＂"],
        '@' => &["@", "＠"],
        '#' => &["#", "＃"],
        '$' => &["$", "＄", "€", "£", "¥"],
        '%' => &["%", "％", "‰"],
        '^' => &["^", "︿"],
        '&' => &["&", "＆"],
        '*' => &["*", "＊", "×", "※", "★", "☆"],
        '_' => &["_", "＿", "——"],
        '+' => &["+", "＋", "±"],
        '|' => &["|", "｜"],
        // 不帶 Shift 的標點
        ',' => &[",", "，", "、"],
        '.' => &[".", "。", "．", "…", "……", "·"],
        '/' => &["/", "／", "÷"],
        ';' | '；' => &[";", "；"],
        '-' => &["-", "—", "——", "－", "–"],
        '\'' => &["'", "、", "‘", "’"],
        '、' => &["、", "'", "\\", "＼"],
        _ => return None,
    })
}

/// 會出現在符號候選窗的按鍵：Shift 符號、` 打出的全形符號，以及不帶 Shift 的標點。
fn is_symbol_key(key: Key) -> bool {
    (key.is_shifted_symbol() || (!key.shifted && ",./;-'".contains(key.ch))) && variants(key.ch).is_some()
}

fn symbol(text: String, segment: &Segment) -> Candidate {
    Candidate { text, range: segment.range.clone(), language: Language::En, reading: None, is_symbol: true }
}

impl Engine {
    /// 一個符號鍵（後面可以跟著空白）的段落，列出可以換成的符號；不是的話回傳 None。
    pub(crate) fn symbol_candidates(&self, analysis: &Analysis, segment: &Segment) -> Option<Vec<Candidate>> {
        let keys = &analysis.keys[segment.range.clone()];
        let key = *keys.first()?;
        if (segment.language == Some(Language::Zh) && !segment.is_pending())
            || !is_symbol_key(key)
            || !keys[1..].iter().all(|k| k.is_space())
        {
            return None;
        }
        let trailing = " ".repeat(keys.len() - 1);
        let current = segment.text.strip_suffix(trailing.as_str()).unwrap_or(&segment.text);
        let mut list: Vec<&str> = vec![current];
        for v in variants(key.ch)? {
            if !list.contains(v) {
                list.push(v);
            }
        }
        Some(list.into_iter().map(|v| symbol(format!("{v}{trailing}"), segment)).collect())
    }

    /// 數字的全形與中文數字寫法（2026 → ２０２６、二〇二六）。
    pub(crate) fn number_variants(&self, segment: &Segment) -> Vec<Candidate> {
        let digits = segment.text.trim_end_matches(' ');
        let trailing = &segment.text[digits.len()..];
        let mut out = vec![full_width_text(digits)];
        if digits.chars().all(|c| c.is_ascii_digit()) {
            const CHINESE: [char; 10] = ['〇', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
            out.push(digits.chars().map(|c| CHINESE[c as usize - '0' as usize]).collect());
        }
        out.into_iter().map(|v| symbol(v + trailing, segment)).collect()
    }
}

/// 半形英數符號轉全形。
fn full_width_text(s: &str) -> String {
    s.chars().map(|c| if ('!'..='~').contains(&c) { char::from_u32(c as u32 + 0xFEE0).unwrap_or(c) } else { c }).collect()
}
