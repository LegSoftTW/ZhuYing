use std::ops::Range;
use std::sync::Arc;

use crate::engine::{backtick_symbol, raw_text, Analysis, Engine, Filter, TUNING};
use crate::model::{Candidate, Key, Kind, Language, Segment, Suggestion};
use crate::syllable;

/// 組字區狀態：原始按鍵、游標、使用者選定的段落，以及目前的最佳判斷。
pub struct Composer {
    keys: Vec<Key>,
    /// 游標位置（按鍵索引）。
    cursor: usize,
    segments: Vec<Segment>,
    /// 前一次送出的文字是中文還是英文，作為判斷的前文。
    pub context: Option<Language>,
    /// 關掉時不提供補完推薦。
    pub suggests_completions: bool,
    pins: Vec<Segment>,
    analysis: Analysis,
    engine: Arc<Engine>,
}

/// 組字區超過這麼多鍵就先送出前面的段落。
pub const MAX_KEYS: usize = 60;
const KEYS_AFTER_AUTO_COMMIT: usize = 40;

fn overlaps(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}

impl Composer {
    pub fn new(engine: Arc<Engine>) -> Composer {
        let analysis = engine.analyze(&[], &[]);
        Composer { keys: vec![], cursor: 0, segments: vec![], context: None, suggests_completions: true, pins: vec![], analysis, engine }
    }

    pub fn keys(&self) -> &[Key] {
        &self.keys
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// 剛按了 `，下一個符號鍵會變成全形符號。
    pub fn awaits_symbol(&self) -> bool {
        self.cursor > 0 && self.keys[self.cursor - 1] == Key::new('`')
    }

    /// 組字區只有 Shift 或 ` 打出的符號：先標示著讓 ↓ 可以換成其他符號，按其他鍵就直接送出。
    pub fn is_symbol_only(&self) -> bool {
        !self.keys.is_empty() && self.keys.iter().all(|k| k.is_shifted_symbol())
    }

    // MARK: 編輯

    pub fn insert(&mut self, key: Key) {
        if self.awaits_symbol() {
            if let Some(symbol) = backtick_symbol(key.ch) {
                self.keys[self.cursor - 1] = Key::shifted(symbol);
                self.update();
                return;
            }
        }
        let cursor = self.cursor;
        self.pins = std::mem::take(&mut self.pins)
            .into_iter()
            .filter_map(|pin| {
                if pin.range.end <= cursor {
                    Some(pin)
                } else if pin.range.start >= cursor {
                    Some(pin.shifted(1))
                } else {
                    None
                }
            })
            .collect();
        self.keys.insert(cursor, key);
        self.cursor += 1;
        self.update();
    }

    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let start = if self.cursor == self.keys.len() { self.cursor - 1 } else { self.previous_boundary() };
        self.remove(start..self.cursor);
    }

    pub fn move_left(&mut self) {
        self.cursor = self.previous_boundary();
    }

    pub fn move_right(&mut self) {
        self.cursor = self.boundaries().into_iter().find(|&b| b > self.cursor).unwrap_or(self.keys.len());
    }

    pub fn move_to_start(&mut self) {
        self.cursor = 0;
    }

    pub fn move_to_end(&mut self) {
        self.cursor = self.keys.len();
    }

    pub fn clear(&mut self) {
        self.keys.clear();
        self.pins.clear();
        self.cursor = 0;
        self.update();
    }

    fn remove(&mut self, range: Range<usize>) {
        let count = range.len() as isize;
        self.pins = std::mem::take(&mut self.pins)
            .into_iter()
            .filter_map(|pin| {
                if pin.range.end <= range.start {
                    Some(pin)
                } else if pin.range.start >= range.end {
                    Some(pin.shifted(-count))
                } else {
                    None
                }
            })
            .collect();
        self.keys.drain(range.clone());
        self.cursor = range.start;
        self.update();
    }

    fn update(&mut self) {
        self.analysis = self.engine.analyze(&self.keys, &self.pins);
        self.segments = self.engine.best_path(&self.analysis, self.context, Filter::None).map(|p| p.0).unwrap_or_default();
    }

    // MARK: 顯示

    /// 組字區要顯示的文字與游標位置（UTF-16 offset）。
    pub fn display(&self) -> (String, usize) {
        let utf16 = |s: &str| s.encode_utf16().count();
        let mut text = String::new();
        let mut cursor: Option<usize> = None;
        for segment in &self.segments {
            if cursor.is_none() && segment.range.contains(&self.cursor) && segment.range.start != self.cursor {
                // 游標在一段中文詞中間：依音節數對應到字
                let inner = self.syllable_starts(segment).iter().filter(|&&s| s <= self.cursor).count();
                let chars: String = segment.text.chars().take(inner).collect();
                cursor = Some(utf16(&text) + utf16(&chars));
            }
            if cursor.is_none() && segment.range.start == self.cursor {
                cursor = Some(utf16(&text));
            }
            text.push_str(&segment.text);
        }
        let cursor = cursor.unwrap_or_else(|| utf16(&text));
        (text, cursor)
    }

    /// 游標可以停的位置：段落邊界，以及中文詞裡每個音節的邊界。
    fn boundaries(&self) -> Vec<usize> {
        let mut result = vec![0, self.keys.len()];
        for segment in &self.segments {
            result.push(segment.range.start);
            result.extend(self.syllable_starts(segment));
        }
        result.sort_unstable();
        result.dedup();
        result
    }

    /// 中文詞裡第二個字起每個音節的起點。
    fn syllable_starts(&self, segment: &Segment) -> Vec<usize> {
        if segment.language != Some(Language::Zh) || segment.is_pending() {
            return vec![];
        }
        let mut starts = vec![];
        let mut p = segment.range.start;
        while p < segment.range.end {
            let Some((end, _)) = self.analysis.syllables.get(p).copied().flatten() else { break };
            starts.push(p);
            p = end;
        }
        starts.into_iter().skip(1).collect()
    }

    fn previous_boundary(&self) -> usize {
        self.boundaries().into_iter().rev().find(|&b| b < self.cursor).unwrap_or(0)
    }

    // MARK: 候選字

    /// 游標前一段（游標在最前面時為第一段）的候選字；另一種語言的解讀排第一。
    /// 游標在中文詞中間時，只看游標前的字。
    pub fn candidates(&self) -> Vec<Candidate> {
        let Some(index) = self.segment_at_cursor() else { return vec![] };
        let mut segment = self.segments[index].clone();
        let mut starts: Vec<usize> = vec![];
        for s in self.segments[..=index].iter().rev() {
            if s.language != Some(Language::Zh) || s.is_pending() {
                break;
            }
            let mut own = vec![s.range.start];
            own.extend(self.syllable_starts(s));
            starts.splice(0..0, own);
        }
        if self.cursor > segment.range.start && self.cursor < segment.range.end && starts.contains(&self.cursor) {
            let lower = segment.range.start;
            let count = starts.iter().filter(|&&s| s >= lower && s < self.cursor).count();
            segment = Segment {
                range: lower..self.cursor,
                text: segment.text.chars().take(count).collect(),
                language: Some(Language::Zh),
                kind: Kind::Phrase,
                reading: None,
                score: segment.score,
            };
            starts.retain(|&s| s < self.cursor);
        }
        self.engine.candidates(&self.analysis, &segment, &starts)
    }

    pub fn select(&mut self, candidate: &Candidate) {
        let current = self.segment_at_cursor().map(|i| self.segments[i].language);
        self.pins.retain(|pin| !overlaps(&pin.range, &candidate.range));
        self.pins.push(Segment {
            range: candidate.range.clone(),
            text: candidate.text.clone(),
            // 符號沒有語言，不改變前文的中英判斷
            language: (!candidate.is_symbol).then_some(candidate.language),
            kind: Kind::Pinned,
            reading: candidate.reading.clone(),
            score: TUNING.pin_score,
        });
        {
            let mut memory = self.engine.memory();
            if let (Language::Zh, Some(reading)) = (candidate.language, &candidate.reading) {
                memory.record_phrase(&candidate.text, reading);
            }
            if !candidate.is_symbol && current.is_some_and(|language| language != Some(candidate.language)) {
                memory.record_language(candidate.language, &raw_text(&self.keys[candidate.range.clone()]));
            }
        }
        self.cursor = self.cursor.max(candidate.range.end);
        self.update();
        // 選完自動往後一格，可以接著改下一個字
        self.move_right();
    }

    fn segment_at_cursor(&self) -> Option<usize> {
        if self.cursor == 0 {
            return (!self.segments.is_empty()).then_some(0);
        }
        self.segments
            .iter()
            .position(|s| s.range.end == self.cursor)
            .or_else(|| self.segments.iter().position(|s| s.range.contains(&(self.cursor - 1))))
    }

    // MARK: 推薦

    /// 游標在最後時，接在組字區後面的推薦：英文字補完，或中文詞補完。
    pub fn suggestion(&self) -> Option<Suggestion> {
        let last = self.segments.last()?;
        if !self.suggests_completions || self.cursor != self.keys.len() {
            return None;
        }
        if last.language == Some(Language::En) {
            self.english_suggestion(last)
        } else {
            self.chinese_suggestion()
        }
    }

    pub fn accept_suggestion(&mut self) {
        let Some(s) = self.suggestion() else { return };
        self.keys.extend(&s.keys);
        self.cursor = self.keys.len();
        self.pins.retain(|pin| !overlaps(&pin.range, &s.pin.range));
        if let (Some(Language::Zh), Some(reading)) = (s.pin.language, &s.pin.reading) {
            self.engine.memory().record_phrase(&s.pin.text, reading);
        }
        self.pins.push(s.pin);
        self.update();
    }

    fn english_suggestion(&self, last: &Segment) -> Option<Suggestion> {
        let typed = &last.text;
        let letters = typed.chars().count();
        if !matches!(last.kind, Kind::Word | Kind::Unknown) || letters < TUNING.suggest_min_letters || !typed.chars().all(char::is_alphabetic) {
            return None;
        }
        let word = self.engine.data.word_completion(typed)?;
        if word.len() < letters + TUNING.suggest_min_suffix {
            return None;
        }
        let mut suffix = word.get(letters..)?.to_string();
        if *typed == typed.to_uppercase() {
            suffix = suffix.to_uppercase();
        }
        let range = last.range.start..self.keys.len() + suffix.len();
        Some(Suggestion {
            keys: suffix.chars().map(|c| Key { ch: c, shifted: c.is_uppercase() }).collect(),
            pin: Segment { range, text: format!("{typed}{suffix}"), language: Some(Language::En), kind: Kind::Pinned, reading: None, score: TUNING.pin_score },
            text: suffix,
        })
    }

    fn chinese_suggestion(&self) -> Option<Suggestion> {
        // 組字區結尾連續的中文字，連同每個字的讀音與起始按鍵
        let mut tail: Vec<(usize, char, String)> = vec![];
        for segment in self.segments.iter().rev() {
            if tail.len() >= TUNING.max_phrase_syllables {
                break;
            }
            let (Some(Language::Zh), false, Some(reading)) = (segment.language, segment.is_pending(), &segment.reading) else { break };
            let readings: Vec<&str> = reading.split('-').collect();
            let chars: Vec<char> = segment.text.chars().collect();
            let mut starts = vec![segment.range.start];
            starts.extend(self.syllable_starts(segment));
            if readings.len() != chars.len() || starts.len() != chars.len() {
                break;
            }
            let own = (0..chars.len()).map(|i| (starts[i], chars[i], readings[i].to_string()));
            tail.splice(0..0, own);
        }
        if tail.len() < 2 {
            return None;
        }

        let data = &self.engine.data;
        for length in (2..=tail.len().min(TUNING.max_phrase_syllables)).rev() {
            let part = &tail[tail.len() - length..];
            let prefix: String = part.iter().map(|p| p.1).collect();
            let typed_reading = part.iter().map(|p| p.2.as_str()).collect::<Vec<_>>().join("-");
            let Some(c) = data.completion(&prefix).filter(|c| c.score >= TUNING.suggest_min_score) else { continue };
            let typed_score = syllable::parse_reading(&typed_reading).and_then(|r| data.lookup(&r).find(|e| e.text == prefix).map(|e| e.score));
            if typed_score.is_some_and(|typed| c.score < typed - TUNING.suggest_max_drop) {
                continue;
            }
            let rest = c.readings.get(length..)?;
            let new_keys: Vec<Key> = rest.iter().flat_map(|&syl| syllable::keys_for(syl)).collect();
            let reading = format!("{typed_reading}-{}", syllable::join(rest));
            return Some(Suggestion {
                text: c.text.chars().skip(length).collect(),
                pin: Segment {
                    range: part[0].0..self.keys.len() + new_keys.len(),
                    text: c.text,
                    language: Some(Language::Zh),
                    kind: Kind::Pinned,
                    reading: Some(reading),
                    score: TUNING.pin_score,
                },
                keys: new_keys,
            });
        }
        None
    }

    // MARK: 送出

    /// 剛打了空白，且最後一段明確是英文時，就直接送出整個組字區。
    pub fn should_commit_after_space(&self) -> bool {
        let Some(last) = self.segments.last() else { return false };
        if self.cursor != self.keys.len() || !self.keys.last().is_some_and(|k| k.is_space()) || last.range.end != self.keys.len() {
            return false;
        }
        // 接受推薦補完的英文字後按空白
        if last.kind == Kind::Space {
            if let Some(previous) = self.segments.iter().rev().nth(1) {
                if previous.kind == Kind::Pinned && previous.language == Some(Language::En) {
                    return true;
                }
            }
        }
        let english = matches!(last.kind, Kind::Word | Kind::Unknown | Kind::Number | Kind::Punct | Kind::Pinned);
        if !english || last.language == Some(Language::Zh) || !last.text.ends_with(' ') {
            return false;
        }
        if last.kind == Kind::Pinned {
            return true;
        }
        let Some((_, best)) = self.engine.best_path(&self.analysis, self.context, Filter::None) else { return false };
        let Some((_, alternative)) = self.engine.best_path(&self.analysis, self.context, Filter::LastIsChinese) else { return true };
        best - alternative >= TUNING.ambiguity_margin
    }

    /// 送出整個組字區；還沒打聲調的注音以原本的按鍵送出。
    pub fn commit_all(&mut self) -> String {
        self.commit(self.segments.len())
    }

    /// 組字區太長時，送出前面的段落，回傳要送出的文字（沒有則為空字串）。
    pub fn commit_overflow(&mut self) -> String {
        if self.keys.len() <= MAX_KEYS {
            return String::new();
        }
        let count = self.segments.iter().position(|s| self.keys.len() - s.range.end <= KEYS_AFTER_AUTO_COMMIT).map_or(0, |i| i + 1);
        self.commit(count)
    }

    fn commit(&mut self, count: usize) -> String {
        let Some(end) = self.segments[..count].last().map(|s| s.range.end) else { return String::new() };
        let mut text = String::new();
        {
            let mut memory = self.engine.memory();
            for segment in &self.segments[..count] {
                if segment.is_pending() {
                    text.push_str(&raw_text(&self.keys[segment.range.clone()]));
                    continue;
                }
                text.push_str(&segment.text);
                let word = segment.text.trim();
                if segment.kind == Kind::Unknown && segment.language == Some(Language::En) && word.chars().count() >= 2 {
                    memory.record_word(word);
                }
                if segment.language.is_some() {
                    self.context = segment.language;
                }
            }
            memory.save();
        }
        if end == self.keys.len() {
            self.clear();
        } else {
            self.remove(0..end);
            self.cursor = self.keys.len();
        }
        text
    }
}
