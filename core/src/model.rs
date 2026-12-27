use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::data::word_code;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Zh,
    En,
}

/// 一次按鍵。`ch` 是實際打出的字元（Shift+a 為 'A'、Shift+, 為 '<'）；
/// 用 ` 打出的全形符號也是一個按鍵，`ch` 就是該符號。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub ch: char,
    pub shifted: bool,
}

impl Key {
    pub fn new(ch: char) -> Key {
        Key { ch, shifted: false }
    }

    pub fn shifted(ch: char) -> Key {
        Key { ch, shifted: true }
    }

    pub(crate) fn is_letter(self) -> bool {
        self.ch.is_ascii_alphabetic()
    }

    pub(crate) fn is_space(self) -> bool {
        self.ch == ' '
    }

    pub(crate) fn is_digit(self) -> bool {
        !self.shifted && self.ch.is_ascii_digit()
    }

    /// 可以出現在英文單字裡的字元。
    pub(crate) fn is_word_char(self) -> bool {
        self.is_letter() || self.ch == '\'' || (!self.shifted && self.ch == '-')
    }

    /// 按著 Shift 打的非字母符號，依前文決定全形或半形。
    pub(crate) fn is_shifted_symbol(self) -> bool {
        self.shifted && !self.is_letter() && !self.is_space()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 中文詞
    Phrase,
    /// 尚未打聲調的注音
    Bopomofo,
    /// 英文字典裡的字
    Word,
    /// 字典外的英數字串
    Unknown,
    Number,
    /// 不帶 Shift 的半形標點
    Punct,
    /// 帶 Shift 的符號
    ShiftedSymbol,
    Space,
    /// 使用者從候選窗選定
    Pinned,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub range: Range<usize>,
    pub text: String,
    pub language: Option<Language>,
    pub kind: Kind,
    /// 中文詞的讀音，音節以 - 連接。
    pub reading: Option<String>,
    pub(crate) score: f64,
    /// 查前後詞搭配用的代碼；中文詞與數字以外是 0。
    pub(crate) code: u32,
}

impl Segment {
    /// 使用者從候選窗選定，或接受推薦的段落。
    pub(crate) fn pinned(range: Range<usize>, text: String, language: Option<Language>, reading: Option<String>, score: f64) -> Segment {
        let code = if language == Some(Language::Zh) { word_code(&text) } else { 0 };
        Segment { range, text, language, kind: Kind::Pinned, reading, score, code }
    }

    /// 打完的中文字詞（不含還沒打聲調的注音、選成注音符號的）。
    pub(crate) fn is_chinese_text(&self) -> bool {
        self.language == Some(Language::Zh) && self.reading.is_some()
    }

    pub(crate) fn is_pending(&self) -> bool {
        self.kind == Kind::Bopomofo
    }

    pub(crate) fn shifted(&self, delta: isize) -> Segment {
        let mut s = self.clone();
        s.range = (self.range.start as isize + delta) as usize..(self.range.end as isize + delta) as usize;
        s
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub text: String,
    pub range: Range<usize>,
    pub language: Language,
    pub(crate) reading: Option<String>,
    /// 符號或數字的另一種寫法：選了不影響中英判斷，也不記成學習記錄。
    pub(crate) is_symbol: bool,
}

/// 組字區結尾的補完推薦。
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    /// 接受後會接在組字區後面的文字。
    pub text: String,
    pub(crate) keys: Vec<Key>,
    /// 接受後整個詞固定下來的段落。
    pub(crate) pin: Segment,
}

impl Suggestion {
    /// 補完後的整個詞。
    pub fn completed(&self) -> &str {
        &self.pin.text
    }
}

/// 打錯一鍵的修正建議。
#[derive(Clone, Debug, PartialEq)]
pub struct Correction {
    /// 修正後會變的那一段文字。
    pub text: String,
    /// 修正後的整串按鍵。
    pub(crate) keys: Vec<Key>,
}
