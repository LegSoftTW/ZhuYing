use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::data::{pair_code, word_code};
use crate::engine::raw_text;
use crate::model::{Key, Language};

/// 選過的次數最多記到這裡：習慣改變時，改選兩次就會換過來。
const MAX_COUNT: u32 = 4;
/// 只有數字的按鍵，連同前面幾個鍵一起記。
const CONTEXT_KEYS: usize = 3;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Store {
    /// 讀音 → 詞 → 選過的次數
    phrases: BTreeMap<String, BTreeMap<String, u32>>,
    /// 單字讀音 → 組字區只有這個字時選的字
    alone: BTreeMap<String, String>,
    /// 選過的字詞與它前面或後面的那個字，中間用空白隔開
    pairs: BTreeSet<String>,
    /// 按鍵字串 → 偏好語言；只有數字的按鍵記成「前面幾個鍵、Tab、按鍵」
    languages: BTreeMap<String, Language>,
    /// 字典外的英文字 → 次數
    words: BTreeMap<String, u32>,
    /// 停在英數模式的 app
    english_apps: HashSet<String>,
}

#[derive(Clone)]
enum Change {
    Phrase { reading: String, text: String },
    Alone { reading: String, text: String },
    /// 記住一組前後字，同時忘掉換成其他同音字的。
    Pair { pair: String, rivals: Vec<String> },
    Mode { app: String, english: bool },
    Language { keys: String, language: Language },
    Word(String),
}

/// 記住使用者選過的詞與中英判斷，存成 JSON。
/// 同一份檔案可能有好幾個程序在用（Windows 上每個 app 各載入一份輸入法），
/// 所以存檔時先讀回別人寫的內容，再補上自己這段時間新增的記錄。
pub struct UserMemory {
    store: Store,
    path: Option<PathBuf>,
    /// 還沒寫進檔案的記錄。
    pending: Vec<Change>,
    /// 上次讀寫時檔案的修改時間與大小。
    stamp: Option<(SystemTime, u64)>,
    longest_english: usize,
    /// store.pairs 換成代碼，查詢時不用組字串。
    pair_codes: HashSet<u32>,
}

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

fn read(path: &Path) -> Option<Store> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// 只有數字的按鍵（`183`、`10 `）本來就常是數字，選過一次中文只在前面的鍵一樣時才算數。
fn language_key(keys: &[Key], range: Range<usize>) -> String {
    let raw = raw_text(&keys[range.clone()]);
    if !raw.chars().all(|c| c.is_ascii_digit() || c == ' ') {
        return raw;
    }
    raw_text(&keys[range.start.saturating_sub(CONTEXT_KEYS)..range.start]) + "\t" + &raw
}

impl UserMemory {
    /// `path` 為 None 時只存在記憶體（測試用）。
    pub fn new(path: Option<PathBuf>) -> UserMemory {
        let mut memory = UserMemory { store: Store::default(), path, pending: vec![], stamp: None, longest_english: 0, pair_codes: HashSet::new() };
        memory.load();
        memory
    }

    fn load(&mut self) {
        let Some(path) = &self.path else { return };
        self.stamp = stamp(path);
        self.store = read(path).unwrap_or_default();
        self.measure();
    }

    fn measure(&mut self) {
        let english = self.store.languages.iter().filter(|(_, l)| **l == Language::En);
        self.longest_english = english.map(|(keys, _)| keys.rsplit('\t').next().unwrap_or(keys).chars().count()).max().unwrap_or(0);
        let pairs = self.store.pairs.iter().filter_map(|pair| pair.split_once(' '));
        self.pair_codes = pairs.map(|(before, after)| pair_code(word_code(before), word_code(after))).collect();
    }

    fn apply(&mut self, change: &Change) {
        match change {
            Change::Phrase { reading, text } => {
                let counts = self.store.phrases.entry(reading.clone()).or_default();
                counts.retain(|other, count| {
                    if other != text {
                        *count = (*count).min(MAX_COUNT) / 2;
                    }
                    *count > 0
                });
                let count = counts.entry(text.clone()).or_default();
                *count = (*count + 1).min(MAX_COUNT);
            }
            Change::Alone { reading, text } => {
                self.store.alone.insert(reading.clone(), text.clone());
            }
            Change::Pair { pair, rivals } => {
                self.store.pairs.retain(|p| !rivals.contains(p));
                self.store.pairs.insert(pair.clone());
            }
            Change::Mode { app, english: true } => {
                self.store.english_apps.insert(app.clone());
            }
            Change::Mode { app, english: false } => {
                self.store.english_apps.remove(app);
            }
            Change::Language { keys, language } => {
                self.store.languages.insert(keys.clone(), *language);
            }
            Change::Word(word) => *self.store.words.entry(word.clone()).or_default() += 1,
        }
    }

    fn record(&mut self, change: Change) {
        self.apply(&change);
        self.measure();
        if self.path.is_some() {
            self.pending.push(change);
        }
    }

    /// 這個讀音最常選的詞；選過的次數一樣多時不偏向任何一個。
    pub(crate) fn preferred(&self, reading: &str) -> Option<&str> {
        let counts = self.store.phrases.get(reading)?;
        let (text, best) = counts.iter().max_by_key(|(_, count)| **count)?;
        (counts.values().filter(|count| *count == best).count() == 1).then_some(text)
    }

    /// 這個讀音選過的所有詞。
    pub(crate) fn chosen(&self, reading: &str) -> impl Iterator<Item = &str> {
        self.store.phrases.get(reading).into_iter().flat_map(|counts| counts.keys().map(String::as_str))
    }

    pub(crate) fn alone(&self, reading: &str) -> Option<&str> {
        self.store.alone.get(reading).map(String::as_str)
    }

    /// 選過相鄰的這兩個字詞（代碼）。
    pub(crate) fn has_pair(&self, before: u32, after: u32) -> bool {
        !self.pair_codes.is_empty() && self.pair_codes.contains(&pair_code(before, after))
    }

    /// `keys[range]` 偏好的語言。
    pub(crate) fn language(&self, keys: &[Key], range: Range<usize>) -> Option<Language> {
        if self.store.languages.is_empty() {
            return None;
        }
        self.store.languages.get(&language_key(keys, range)).copied()
    }

    pub(crate) fn english_apps(&self) -> &HashSet<String> {
        &self.store.english_apps
    }

    /// 偏好原樣輸出的按鍵字串中最長的長度（沒有就是 0）。
    pub(crate) fn longest_english(&self) -> usize {
        self.longest_english
    }

    pub(crate) fn word_count(&self, word: &str) -> u32 {
        self.store.words.get(&word.to_lowercase()).copied().unwrap_or(0)
    }

    pub(crate) fn record_phrase(&mut self, text: &str, reading: &str) {
        self.record(Change::Phrase { reading: reading.into(), text: text.into() });
    }

    pub(crate) fn record_alone(&mut self, text: &str, reading: &str) {
        self.record(Change::Alone { reading: reading.into(), text: text.into() });
    }

    pub(crate) fn record_pair(&mut self, pair: String, rivals: Vec<String>) {
        self.record(Change::Pair { pair, rivals });
    }

    pub(crate) fn record_mode(&mut self, app: &str, english: bool) {
        self.record(Change::Mode { app: app.into(), english });
        self.save();
    }

    pub(crate) fn record_language(&mut self, language: Language, keys: &[Key], range: Range<usize>) {
        self.record(Change::Language { keys: language_key(keys, range), language });
    }

    pub(crate) fn record_word(&mut self, word: &str) {
        self.record(Change::Word(word.to_lowercase()));
    }

    /// 清掉所有學習記錄；每個 app 的模式不算。
    pub fn clear(&mut self) {
        self.store = Store { english_apps: std::mem::take(&mut self.store.english_apps), ..Store::default() };
        self.pending.clear();
        self.measure();
        self.write();
    }

    /// 有新記錄才寫檔。
    pub(crate) fn save(&mut self) {
        let Some(path) = self.path.clone() else { return };
        if self.pending.is_empty() {
            return;
        }
        if stamp(&path) != self.stamp {
            if let Some(disk) = read(&path) {
                self.store = disk;
                for change in std::mem::take(&mut self.pending) {
                    self.apply(&change);
                }
                self.measure();
            }
        }
        self.pending.clear();
        self.write();
    }

    /// 檔案被別的程序改過，而自己沒有還沒存的記錄時，重新讀入。
    pub fn refresh(&mut self) {
        let Some(path) = &self.path else { return };
        if self.pending.is_empty() && stamp(path) != self.stamp {
            self.load();
        }
    }

    fn write(&mut self) {
        let Some(path) = &self.path else { return };
        let Ok(json) = serde_json::to_vec(&self.store) else { return };
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        if fs::write(&temp, json).and_then(|_| fs::rename(&temp, path)).is_err() {
            let _ = fs::remove_file(&temp);
        }
        self.stamp = stamp(path);
    }
}
