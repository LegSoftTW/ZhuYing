//! 詞庫檔（zhuying.dat）：建置時排好的二進位格式，執行時直接對映檔案查詢，不展開到記憶體。
//!
//! 檔頭是識別碼加上各區段的位置與長度；數字都是 little-endian。
//! - 中文詞：依讀音（音節編碼序列）排序的群組，每 [`LEX_BLOCK`] 組記一個位置供二分搜尋。
//!   群組 = 音節數 u8、詞數 u8、音節 u16…、詞（分數編號 u16、每個字的編號 u16…）…
//!   詞的字數一定等於音節數；字與分數另有對照表，分數存 −log10 機率 × 10000。
//! - 注音前綴 → 以此開頭的常用字最高分。
//! - 可補完的詞（三個字以上）依文字排序，用來找「以某些字開頭的最常用詞」。
//! - 前後詞搭配：前後兩個詞的雜湊值 → 加分。高 16 位元查索引，低 16 位元與加分（× 50）依序排在一起。
//! - 英文字：依字母排序，每 [`ENG_BLOCK`] 個字一塊，塊內只存跟前一個字不同的結尾；
//!   記的是字頻名次，名次 → Zipf 頻率另有對照表。

use std::cmp::Ordering;
use std::io;
use std::path::Path;

use crate::syllable::Syl;

pub(crate) const MAGIC: &[u8; 4] = b"ZYD2";
pub(crate) const SECTIONS: usize = 12;
pub(crate) const LEX_INDEX: usize = 0;
pub(crate) const LEX_GROUPS: usize = 1;
pub(crate) const LEX_CHARS: usize = 2;
pub(crate) const LEX_SCORES: usize = 3;
pub(crate) const LEX_PREFIX: usize = 4;
pub(crate) const LEX_COMPLETE: usize = 5;
pub(crate) const ENG_INDEX: usize = 6;
pub(crate) const ENG_WORDS: usize = 7;
pub(crate) const ENG_ZIPF: usize = 8;
pub(crate) const ENG_SHORT: usize = 9;
pub(crate) const CTX_INDEX: usize = 10;
pub(crate) const CTX_PAIRS: usize = 11;
/// 前後詞加分的刻度。
pub(crate) const CTX_SCALE: f64 = 50.0;
/// 搭配表裡代表任何數字的「詞」。
pub(crate) const NUMBER_WORD: &str = "#";
pub(crate) const LEX_BLOCK: usize = 8;
pub(crate) const ENG_BLOCK: usize = 16;
pub(crate) const SCORE_SCALE: f64 = 10000.0;
/// Zipf 3.00 以上才算常用字，會拿來推薦補完。
pub(crate) const COMMON_ZIPF: u16 = 300;
pub(crate) const NONE: u32 = u32::MAX;

enum Bytes {
    Mapped(memmap2::Mmap),
    Owned(Vec<u8>),
}

pub struct Data {
    bytes: Bytes,
    sections: [(usize, usize); SECTIONS],
    /// 名次小於這個數的英文字是常用字。
    common_ranks: u32,
}

pub struct Entry {
    pub text: String,
    pub score: f64,
}

/// 同一個讀音的詞，依分數由高到低。
#[derive(Clone)]
pub struct Entries<'a> {
    data: &'a Data,
    bytes: &'a [u8],
    /// 每個詞佔幾個位元組。
    size: usize,
}

pub(crate) struct Completion {
    pub text: String,
    /// 每個字的讀音。
    pub readings: Vec<Syl>,
    pub score: f64,
}

/// 詞的雜湊值；0 保留給「不是中文詞或數字」。
pub(crate) fn word_code(word: &str) -> u32 {
    let hash = word.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    hash.max(1)
}

pub(crate) fn char_code(c: char) -> u32 {
    word_code(c.encode_utf8(&mut [0; 4]))
}

/// 前後兩個詞合起來的雜湊值。
pub(crate) fn pair_code(before: u32, after: u32) -> u32 {
    let mixed = ((before as u64) << 32 | after as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((mixed ^ (mixed >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9) >> 32) as u32
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    b.get(i..i + 2).map_or(0, |s| u16::from_le_bytes([s[0], s[1]]))
}

fn u24_at(b: &[u8], i: usize) -> u32 {
    b.get(i..i + 3).map_or(0, |s| u32::from_le_bytes([s[0], s[1], s[2], 0]))
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    b.get(i..i + 4).map_or(0, |s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn score(magnitude: u32) -> f64 {
    -(magnitude as f64) / SCORE_SCALE
}

/// 第一個讓 `before` 為假的索引（`before` 對前段為真、後段為假）。
fn partition(count: usize, before: impl Fn(usize) -> bool) -> usize {
    let (mut lo, mut hi) = (0, count);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if before(mid) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

impl Iterator for Entries<'_> {
    type Item = Entry;

    fn next(&mut self) -> Option<Entry> {
        let entry = self.bytes.get(..self.size)?;
        self.bytes = &self.bytes[self.size..];
        Some(Entry { text: self.data.chars(entry).collect(), score: self.data.entry_score(entry) })
    }
}

struct Group<'a> {
    syllables: &'a [u8],
    entries: &'a [u8],
    /// 每個詞佔幾個位元組。
    size: usize,
    /// 下一組的位置。
    next: usize,
}

fn compare(syllables: &[u8], key: &[Syl]) -> Ordering {
    let own = syllables.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]));
    own.cmp(key.iter().map(|s| s.0))
}

/// 依序讀英文字：塊內每筆只存跟前一個字不同的結尾，要從塊的開頭一路讀下來。
struct Words<'a> {
    bytes: &'a [u8],
    next: usize,
    word: [u8; 255],
    len: usize,
    rank: u32,
}

impl Words<'_> {
    /// 讀下一筆：共用長度與結尾長度各 4 位元（結尾 15 以上另用一個位元組）、結尾、名次 u24。
    fn advance(&mut self) -> bool {
        let Some(&header) = self.bytes.get(self.next) else { return false };
        let shared = (header >> 4) as usize;
        let mut start = self.next + 1;
        let mut rest = (header & 15) as usize;
        if rest == 15 {
            rest = self.bytes.get(start).copied().unwrap_or(0) as usize;
            start += 1;
        }
        let Some(tail) = self.bytes.get(start..start + rest) else { return false };
        if shared > self.len || shared + rest > self.word.len() {
            return false;
        }
        self.word[shared..shared + rest].copy_from_slice(tail);
        self.len = shared + rest;
        self.rank = u24_at(self.bytes, start + rest);
        self.next = start + rest + 3;
        true
    }

    fn word(&self) -> &[u8] {
        &self.word[..self.len]
    }
}

impl Data {
    /// 對映詞庫檔。
    pub fn open(path: &Path) -> io::Result<Data> {
        let file = std::fs::File::open(path)?;
        // 檔案只在安裝或更新時被替換，執行期間內容不會變。
        let map = unsafe { memmap2::Mmap::map(&file)? };
        Data::new(Bytes::Mapped(map))
    }

    pub fn from_vec(bytes: Vec<u8>) -> io::Result<Data> {
        Data::new(Bytes::Owned(bytes))
    }

    fn new(bytes: Bytes) -> io::Result<Data> {
        let mut data = Data { bytes, sections: [(0, 0); SECTIONS], common_ranks: NONE };
        let all = data.bytes();
        let invalid = || io::Error::new(io::ErrorKind::InvalidData, "詞庫檔格式不符");
        if all.get(..4) != Some(MAGIC.as_slice()) || all.len() < 4 + SECTIONS * 8 {
            return Err(invalid());
        }
        let mut sections = [(0, 0); SECTIONS];
        for (i, section) in sections.iter_mut().enumerate() {
            let offset = u32_at(all, 4 + i * 8) as usize;
            let len = u32_at(all, 8 + i * 8) as usize;
            if offset.checked_add(len).is_none_or(|end| end > all.len()) {
                return Err(invalid());
            }
            *section = (offset, len);
        }
        data.sections = sections;
        let zipf = data.section(ENG_ZIPF);
        data.common_ranks = (0..zipf.len() / 6)
            .find(|i| u16_at(zipf, i * 6 + 4) < COMMON_ZIPF)
            .map_or(NONE, |i| u32_at(zipf, i * 6));
        Ok(data)
    }

    fn bytes(&self) -> &[u8] {
        match &self.bytes {
            Bytes::Mapped(map) => map,
            Bytes::Owned(vec) => vec,
        }
    }

    fn section(&self, index: usize) -> &[u8] {
        let (offset, len) = self.sections[index];
        &self.bytes()[offset..offset + len]
    }

    // MARK: 中文

    fn group(&self, offset: usize) -> Option<Group<'_>> {
        let groups = self.section(LEX_GROUPS);
        let header = groups.get(offset..offset + 2)?;
        let size = 2 + header[0] as usize * 2;
        let entries = offset + size;
        let end = entries + header[1] as usize * size;
        Some(Group { syllables: groups.get(offset + 2..entries)?, entries: groups.get(entries..end)?, size, next: end })
    }

    fn find_group(&self, key: &[Syl]) -> Option<Group<'_>> {
        let index = self.section(LEX_INDEX);
        let head = |block: usize| self.group(u32_at(index, block * 4) as usize);
        let block = partition(index.len() / 4, |b| {
            head(b).is_some_and(|g| compare(g.syllables, key) != Ordering::Greater)
        });
        let mut offset = u32_at(index, block.checked_sub(1)? * 4) as usize;
        for _ in 0..LEX_BLOCK {
            let group = self.group(offset)?;
            match compare(group.syllables, key) {
                Ordering::Equal => return Some(group),
                Ordering::Greater => return None,
                Ordering::Less => offset = group.next,
            }
        }
        None
    }

    /// 一個詞的字。
    fn chars<'a>(&'a self, entry: &'a [u8]) -> impl Iterator<Item = char> + 'a {
        let table = self.section(LEX_CHARS);
        entry[2..].chunks_exact(2).map(move |c| {
            let index = u16::from_le_bytes([c[0], c[1]]) as usize;
            char::from_u32(u24_at(table, index * 3)).unwrap_or(char::REPLACEMENT_CHARACTER)
        })
    }

    fn entry_score(&self, entry: &[u8]) -> f64 {
        score(u32_at(self.section(LEX_SCORES), u16_at(entry, 0) as usize * 4))
    }

    /// 這個讀音的詞，依分數由高到低。
    pub fn lookup(&self, reading: &[Syl]) -> Entries<'_> {
        match self.find_group(reading) {
            Some(group) => Entries { data: self, bytes: group.entries, size: group.size },
            None => Entries { data: self, bytes: &[], size: 1 },
        }
    }

    /// 是不是存在的單一音節（含聲調）。
    pub(crate) fn is_syllable(&self, syl: Syl) -> bool {
        self.find_group(&[syl]).is_some()
    }

    /// 以這些注音符號（不含聲調）開頭的常用字中最高分。
    pub(crate) fn prefix_best(&self, symbols: Syl) -> Option<f64> {
        let table = self.section(LEX_PREFIX);
        let count = table.len() / 6;
        let i = partition(count, |i| u16_at(table, i * 6) < symbols.0);
        (i < count && u16_at(table, i * 6) == symbols.0).then(|| score(u32_at(table, i * 6 + 2)))
    }

    /// 以 `prefix`（兩個字以上）開頭、比它長的詞中最常用的。
    pub(crate) fn completion(&self, prefix: &str) -> Option<Completion> {
        // 每筆是「群組位置 << 8 | 群組裡第幾個詞」
        let table = self.section(LEX_COMPLETE);
        let count = table.len() / 4;
        let entry = |i: usize| {
            let value = u32_at(table, i * 4) as usize;
            let group = self.group(value >> 8)?;
            let start = (value & 0xFF) * group.size;
            Some((group.entries.get(start..start + group.size)?, group))
        };
        let length = prefix.chars().count();
        let start = partition(count, |i| entry(i).is_some_and(|(e, _)| self.chars(e).cmp(prefix.chars()) == Ordering::Less));
        let mut best: Option<(&[u8], Group<'_>, f64)> = None;
        for i in start..count {
            let Some((e, group)) = entry(i) else { break };
            let mut chars = self.chars(e);
            if !prefix.chars().all(|c| chars.next() == Some(c)) {
                break;
            }
            let score = self.entry_score(e);
            if group.syllables.len() / 2 > length && best.as_ref().is_none_or(|b| score > b.2) {
                best = Some((e, group, score));
            }
        }
        let (e, group, score) = best?;
        let readings = group.syllables.chunks_exact(2).map(|c| Syl(u16::from_le_bytes([c[0], c[1]]))).collect();
        Some(Completion { text: self.chars(e).collect(), readings, score })
    }

    /// `before` 後面緊接著 `after` 時的加分；沒有特別常一起出現就是 0。
    pub(crate) fn context(&self, before: u32, after: u32) -> f64 {
        let code = pair_code(before, after);
        let (index, pairs) = (self.section(CTX_INDEX), self.section(CTX_PAIRS));
        let bucket = (code >> 16) as usize * 4;
        let range = u32_at(index, bucket) as usize * 3..u32_at(index, bucket + 4) as usize * 3;
        let low = (code as u16).to_le_bytes();
        pairs.get(range).and_then(|b| b.chunks_exact(3).find(|p| p[..2] == low)).map_or(0.0, |p| p[2] as f64 / CTX_SCALE)
    }

    // MARK: 英文

    fn words(&self, offset: usize) -> Words<'_> {
        Words { bytes: self.section(ENG_WORDS), next: offset, word: [0; 255], len: 0, rank: 0 }
    }

    /// 從第一個不小於 `key` 的英文字開始讀；沒有這樣的字就回傳 None。
    fn seek(&self, key: &[u8]) -> Option<Words<'_>> {
        let index = self.section(ENG_INDEX);
        let head_before = |block: usize| {
            let mut head = self.words(u32_at(index, block * 4) as usize);
            head.advance() && head.word() < key
        };
        let block = partition(index.len() / 4, head_before);
        let mut words = self.words(u32_at(index, block.saturating_sub(1) * 4) as usize);
        while words.advance() {
            if words.word() >= key {
                return Some(words);
            }
        }
        None
    }

    fn rank(&self, key: &[u8]) -> Option<u32> {
        let words = self.seek(key)?;
        (words.word() == key).then_some(words.rank)
    }

    /// 名次 → log10 機率（Zipf − 9）。
    fn rank_score(&self, rank: u32) -> f64 {
        let table = self.section(ENG_ZIPF);
        let i = partition(table.len() / 6, |i| u32_at(table, i * 6) <= rank);
        u16_at(table, i.saturating_sub(1) * 6 + 4) as f64 / 100.0 - 9.0
    }

    /// 以 `key` 開頭、比它長的常用字中最常用的。
    fn best_longer(&self, key: &[u8]) -> Option<(String, u32)> {
        let found = |words: &Words| (String::from_utf8_lossy(words.word()).into_owned(), words.rank);
        if key.is_empty() {
            return None;
        }
        if key.len() <= 2 && key.iter().all(u8::is_ascii_lowercase) {
            // 一、兩個字母開頭的字太多，建置時先算好是排序後的第幾個字
            let slot = match key {
                [a] => (a - b'a') as usize,
                _ => 26 + (key[0] - b'a') as usize * 26 + (key[1] - b'a') as usize,
            };
            let position = u32_at(self.section(ENG_SHORT), slot * 4);
            if position == NONE {
                return None;
            }
            let block = position as usize / ENG_BLOCK;
            let mut words = self.words(u32_at(self.section(ENG_INDEX), block * 4) as usize);
            for _ in 0..=position as usize % ENG_BLOCK {
                if !words.advance() {
                    return None;
                }
            }
            return Some(found(&words));
        }
        let mut best: Option<(String, u32)> = None;
        let mut words = self.seek(key)?;
        while words.word().starts_with(key) {
            if words.len > key.len() && words.rank < self.common_ranks && best.as_ref().is_none_or(|b| words.rank < b.1) {
                best = Some(found(&words));
            }
            if !words.advance() {
                break;
            }
        }
        best
    }

    /// 英文字的 log10 機率；不分大小寫。
    pub fn word_score(&self, word: &str) -> Option<f64> {
        let key = word.to_ascii_lowercase();
        self.rank(key.as_bytes()).map(|rank| self.rank_score(rank))
    }

    /// 以 `prefix` 開頭、比它長的常用字中最高的分數。
    pub(crate) fn prefix_score(&self, prefix: &str) -> Option<f64> {
        let key = prefix.to_ascii_lowercase();
        self.best_longer(key.as_bytes()).map(|(_, rank)| self.rank_score(rank))
    }

    /// 以 `prefix` 開頭、最常用的較長單字；`prefix` 本身就是更常用的字時不補。
    pub(crate) fn word_completion(&self, prefix: &str) -> Option<String> {
        let key = prefix.to_ascii_lowercase();
        let (word, rank) = self.best_longer(key.as_bytes())?;
        let own = self.rank(key.as_bytes()).map_or(f64::NEG_INFINITY, |r| self.rank_score(r));
        (self.rank_score(rank) > own).then_some(word)
    }
}
