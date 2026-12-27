use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::model::Language;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Store {
    /// 讀音 → 詞 → 次數
    phrases: BTreeMap<String, BTreeMap<String, u32>>,
    /// 按鍵字串 → 偏好語言
    languages: BTreeMap<String, Language>,
    /// 字典外的英文字 → 次數
    words: BTreeMap<String, u32>,
}

#[derive(Clone)]
enum Change {
    Phrase { reading: String, text: String },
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
}

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

fn read(path: &Path) -> Option<Store> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

impl UserMemory {
    /// `path` 為 None 時只存在記憶體（測試用）。
    pub fn new(path: Option<PathBuf>) -> UserMemory {
        let mut memory = UserMemory { store: Store::default(), path, pending: vec![], stamp: None, longest_english: 0 };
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
        self.longest_english = english.map(|(keys, _)| keys.chars().count()).max().unwrap_or(0);
    }

    fn apply(&mut self, change: &Change) {
        match change {
            Change::Phrase { reading, text } => {
                *self.store.phrases.entry(reading.clone()).or_default().entry(text.clone()).or_default() += 1;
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

    pub(crate) fn phrases(&self, reading: &str) -> Option<&BTreeMap<String, u32>> {
        self.store.phrases.get(reading).filter(|p| !p.is_empty())
    }

    pub(crate) fn language(&self, keys: &str) -> Option<Language> {
        // 單獨一個聲調鍵本來就只會照原樣輸出；以前選過而記下來的，會妨礙它當聲調
        if matches!(keys, " " | "3" | "4" | "6" | "7") {
            return None;
        }
        self.store.languages.get(keys).copied()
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

    pub(crate) fn record_language(&mut self, language: Language, keys: &str) {
        self.record(Change::Language { keys: keys.into(), language });
    }

    pub(crate) fn record_word(&mut self, word: &str) {
        self.record(Change::Word(word.to_lowercase()));
    }

    /// 清掉所有學習記錄。
    pub fn clear(&mut self) {
        self.store = Store::default();
        self.pending.clear();
        self.longest_english = 0;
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
