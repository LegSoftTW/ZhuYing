use std::collections::HashSet;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

use crate::data::{Data, Entry};
use crate::memory::UserMemory;
use crate::model::{Candidate, Key, Kind, Language, Segment};
use crate::predict::Predictor;
use crate::syllable::{self, Syl};

pub(crate) struct Tuning {
    /// 中英切換
    pub switch_penalty: f64,
    /// 兩個英文字中間沒有空白就黏在一起
    pub glued_word_penalty: f64,
    /// 按過 Shift 的英文字，前面至少這麼多鍵不能拿來組注音
    pub shift_min_letters: usize,
    /// 沒被英文字吸收的空白
    pub space_score: f64,
    pub number_base: f64,
    pub number_per_digit: f64,
    /// a、i 以外的單一字母很少單獨當英文字
    pub single_letter_penalty: f64,
    pub punct_score: f64,
    /// 字典外的英數字串
    pub unknown_base: f64,
    pub unknown_per_char: f64,
    /// 使用者打過的字典外英文字
    pub user_word_score: f64,
    /// 還沒打聲調的注音
    pub pending_penalty: f64,
    /// 還沒打完的英文字
    pub prefix_penalty: f64,
    pub user_phrase_bonus: f64,
    pub user_language_bonus: f64,
    pub pin_score: f64,
    pub fallback_score: f64,
    pub ambiguity_margin: f64,
    pub max_phrase_syllables: usize,
    pub max_word_length: usize,
    /// 原樣按鍵與注音放在候選窗第一頁最後兩格（第 8、9 個）
    pub literal_slot: usize,
    /// 起點不同的音節，最多幾個字排在候選窗第一頁
    pub other_front: usize,
    /// 英文打到幾個字母才推薦
    pub suggest_min_letters: usize,
    /// 補上的部分至少幾個字母
    pub suggest_min_suffix: usize,
    /// 中文補完後的詞最多比已打的詞少見多少
    pub suggest_max_drop: f64,
    pub suggest_min_score: f64,
    /// 打錯的鍵離湊不成字詞的段落最多幾鍵（一個音節最多四鍵）
    pub correct_reach: usize,
    /// 修正成中文時，分數至少要比原本高多少
    pub correct_margin: f64,
    /// 修正成英文字時，至少幾個字母、多常用的字才提
    pub correct_min_letters: usize,
    pub correct_min_word: f64,
}

pub(crate) const TUNING: Tuning = Tuning {
    switch_penalty: 1.0,
    glued_word_penalty: 4.0,
    shift_min_letters: 2,
    space_score: -1.5,
    number_base: -3.0,
    number_per_digit: -0.3,
    single_letter_penalty: 1.5,
    punct_score: -2.5,
    unknown_base: -6.0,
    unknown_per_char: -0.4,
    user_word_score: -4.0,
    pending_penalty: 0.5,
    prefix_penalty: 0.8,
    user_phrase_bonus: 1.0,
    user_language_bonus: 3.0,
    pin_score: 100.0,
    fallback_score: -20.0,
    ambiguity_margin: 2.0,
    max_phrase_syllables: 6,
    max_word_length: 30,
    literal_slot: 7,
    other_front: 4,
    suggest_min_letters: 3,
    suggest_min_suffix: 2,
    suggest_max_drop: 0.7,
    suggest_min_score: -6.5,
    correct_reach: 3,
    correct_margin: 5.0,
    correct_min_letters: 4,
    correct_min_word: -5.0,
};

/// 同一個程序裡所有輸入對象共用的狀態。
#[derive(Default)]
pub(crate) struct Shared {
    /// 英數模式：按鍵全部原樣輸出。
    pub english_only: bool,
    /// 單獨按下 Shift 的時間（秒）。
    pub shift_down_at: Option<f64>,
}

/// 中英混打判斷：把整串按鍵當成一張格子圖（中文詞、英文字、數字、標點都是邊），
/// 用 Viterbi 找出總分最高的切法。分數都是 log10 機率，中英文可以直接比較。
pub struct Engine {
    pub data: Arc<Data>,
    memory: Mutex<UserMemory>,
    pub(crate) shared: Mutex<Shared>,
    predictor: RwLock<Option<Arc<dyn Predictor>>>,
}

/// 一串按鍵的分析結果，供切段與候選字共用。
pub(crate) struct Analysis {
    pub keys: Vec<Key>,
    /// syllables[i]：從 i 開始的完整音節（以聲調鍵結尾）的結尾位置與讀音。
    pub syllables: Vec<Option<(usize, Syl)>>,
    pub edges: Vec<Vec<Segment>>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Filter {
    None,
    /// 最後一段必須是中文
    LastIsChinese,
    ChineseOnly,
    NonChinese,
}

pub(crate) fn full_width(c: char) -> Option<char> {
    Some(match c {
        '<' => '，',
        '>' => '。',
        '?' => '？',
        ':' => '：',
        '!' => '！',
        '(' => '（',
        ')' => '）',
        '{' => '「',
        '}' => '」',
        _ => return None,
    })
}

/// 先按 ` 再按這些鍵，一律輸出全形符號。
pub(crate) fn backtick_symbol(c: char) -> Option<char> {
    Some(match c {
        ',' => '，',
        '.' => '。',
        ';' => '；',
        '\'' | '\\' => '、',
        '[' => '「',
        ']' => '」',
        '~' => '～',
        _ => return full_width(c),
    })
}

pub(crate) fn raw_text(keys: &[Key]) -> String {
    keys.iter().map(|k| k.ch).collect()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// 按過 Shift 的英文字裡，不能拿來組注音的鍵：開頭到最後一次按 Shift 的字母（至少兩個鍵）。
/// 再後面的可能還是同一個字（iPhone），也可能已經接著打中文（App我），照一般方式判斷。
fn locked_keys(keys: &[Key]) -> Vec<bool> {
    let mut locked = vec![false; keys.len()];
    let mut start = 0;
    while start < keys.len() {
        let word = keys[start..].iter().take_while(|k| k.is_letter() || k.ch == '\'').count();
        if let Some(last) = keys[start..start + word].iter().rposition(|k| k.shifted && k.is_letter()) {
            locked[start..start + (last + 1).max(TUNING.shift_min_letters).min(word)].fill(true);
        }
        start += word + 1;
    }
    locked
}

struct Edges<'a> {
    keys: &'a [Key],
    memory: &'a UserMemory,
    /// 學過的中英判斷要不要加分。
    learned: bool,
    out: Vec<Segment>,
}

impl Edges<'_> {
    fn add(&mut self, range: Range<usize>, text: String, language: Option<Language>, kind: Kind, score: f64, reading: Option<String>) {
        let mut score = score;
        if self.learned && language.is_some() && kind != Kind::Bopomofo && self.memory.language(&raw_text(&self.keys[range.clone()])) == language {
            score += TUNING.user_language_bonus;
        }
        self.out.push(Segment { range, text, language, kind, reading, score });
    }

    /// 英文類的邊可以順便吃掉後面一個空白。
    fn add_with_space(&mut self, range: Range<usize>, text: String, language: Option<Language>, kind: Kind, score: f64) {
        let end = range.end;
        self.add(range.clone(), text.clone(), language, kind, score, None);
        if end < self.keys.len() && self.keys[end].is_space() {
            self.add(range.start..end + 1, text + " ", language, kind, score, None);
        }
    }
}

impl Engine {
    pub fn new(data: Arc<Data>, memory: UserMemory) -> Engine {
        Engine { data, memory: Mutex::new(memory), shared: Mutex::default(), predictor: RwLock::new(None) }
    }

    /// `data`：詞庫檔；`memory`：學習記錄檔。
    pub fn open(data: &Path, memory: Option<PathBuf>) -> io::Result<Engine> {
        Ok(Engine::new(Arc::new(Data::open(data)?), UserMemory::new(memory)))
    }

    pub fn memory(&self) -> MutexGuard<'_, UserMemory> {
        lock(&self.memory)
    }

    pub(crate) fn shared(&self) -> MutexGuard<'_, Shared> {
        lock(&self.shared)
    }

    /// 掛上（或卸下）續寫預測的外掛。
    pub fn set_predictor(&self, predictor: Option<Arc<dyn Predictor>>) {
        *self.predictor.write().unwrap_or_else(|e| e.into_inner()) = predictor;
    }

    pub(crate) fn predictor(&self) -> Option<Arc<dyn Predictor>> {
        self.predictor.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    // MARK: 分析

    pub(crate) fn analyze(&self, keys: &[Key], pins: &[Segment]) -> Analysis {
        let n = keys.len();
        let locked = locked_keys(keys);
        let syllables: Vec<_> = (0..n).map(|i| self.syllable(keys, i).filter(|(end, _)| !locked[i..*end].contains(&true))).collect();
        let memory = self.memory();
        let mut edges: Vec<Vec<Segment>> = (0..n).map(|i| self.make_edges(keys, i, &syllables, &locked, &memory)).collect();
        for pin in pins {
            if pin.range.end <= n {
                if let Some(list) = edges.get_mut(pin.range.start) {
                    list.push(pin.clone());
                }
            }
        }
        Analysis { keys: keys.to_vec(), syllables, edges }
    }

    fn syllable(&self, keys: &[Key], i: usize) -> Option<(usize, Syl)> {
        let mut t = i + 1;
        while t < keys.len() && t <= i + 3 {
            let key = keys[t];
            if let Some(tone) = syllable::tone_for_key(key.ch).filter(|_| !key.shifted) {
                let syl = syllable::ordered_symbols(&keys[i..t])?.with_tone(tone);
                return self.data.is_syllable(syl).then_some((t + 1, syl));
            }
            t += 1;
        }
        None
    }

    fn make_edges(&self, keys: &[Key], i: usize, syllables: &[Option<(usize, Syl)>], locked: &[bool], memory: &UserMemory) -> Vec<Segment> {
        let n = keys.len();
        let key = keys[i];
        let mut edges = Edges { keys, memory, learned: true, out: vec![] };

        // 中文詞。第一個音節其實是更長音節的結尾時（「a87」嗎 裡的「87」），
        // 學過的「87 是中文」說的不是這種情況，不能拿來把前面的鍵拆出去
        let first_end = syllables[i].map(|(end, _)| end);
        edges.learned = !(i.saturating_sub(3)..i).any(|start| first_end.is_some() && syllables[start].map(|(end, _)| end) == first_end);
        let mut pos = i;
        let mut readings: Vec<Syl> = vec![];
        while readings.len() < TUNING.max_phrase_syllables && pos < n {
            let Some((end, syl)) = syllables[pos] else { break };
            readings.push(syl);
            pos = end;
            let reading = syllable::join(&readings);
            if let Some((text, score)) = self.best_phrase(&readings, &reading, memory) {
                edges.add(i..pos, text, Some(Language::Zh), Kind::Phrase, score, Some(reading));
            }
        }

        edges.learned = true;

        // 還沒打聲調的注音（只會出現在最後）
        if n - i <= 3 && !locked[i..n].contains(&true) {
            if let Some(symbols) = syllable::ordered_symbols(&keys[i..n]) {
                if let Some(best) = self.data.prefix_best(symbols) {
                    edges.add(i..n, symbols.to_string(), Some(Language::Zh), Kind::Bopomofo, best - TUNING.pending_penalty, None);
                }
            }
        }

        // 英文字
        if key.is_letter() {
            let mut q = i;
            while q < n && q - i < TUNING.max_word_length && keys[q].is_word_char() {
                q += 1;
                if !keys[q - 1].is_letter() {
                    continue;
                }
                let word = raw_text(&keys[i..q]);
                let mut kind = Kind::Word;
                let mut score = match self.data.word_score(&word) {
                    Some(s) if q - i == 1 && !"aAiI".contains(&word) => s - TUNING.single_letter_penalty,
                    Some(s) => s,
                    None => {
                        kind = Kind::Unknown;
                        if self.knows_word(&word, memory) {
                            TUNING.user_word_score
                        } else {
                            TUNING.unknown_base + TUNING.unknown_per_char * (q - i) as f64
                        }
                    }
                };
                if q == n {
                    if let Some(p) = self.data.prefix_score(&word) {
                        score = score.max(p - TUNING.prefix_penalty);
                    }
                }
                edges.add_with_space(i..q, word, Some(Language::En), kind, score);
            }
        }

        // 數字
        if key.is_digit() {
            let mut q = i;
            while q < n {
                let k = keys[q];
                if k.is_digit() {
                    q += 1;
                    let score = TUNING.number_base + TUNING.number_per_digit * (q - i) as f64;
                    edges.add_with_space(i..q, raw_text(&keys[i..q]), None, Kind::Number, score);
                } else if !k.shifted && (k.ch == '.' || k.ch == ',') && q + 1 < n && keys[q + 1].is_digit() {
                    q += 1;
                } else {
                    break;
                }
            }
        }

        // 標點與空白
        if !key.shifted && ",./;-'".contains(key.ch) {
            edges.add_with_space(i..i + 1, key.ch.to_string(), Some(Language::En), Kind::Punct, TUNING.punct_score);
        }
        if key.is_shifted_symbol() {
            edges.add(i..i + 1, key.ch.to_string(), None, Kind::ShiftedSymbol, 0.0, None);
        }
        if key.is_space() {
            edges.add(i..i + 1, " ".into(), None, Kind::Space, TUNING.space_score, None);
        }

        // 使用者選過原樣輸出的按鍵（例如「2. 」不要變成「都」）
        let mut q = i;
        while q < n && q - i < memory.longest_english() {
            q += 1;
            let raw = raw_text(&keys[i..q]);
            if memory.language(&raw) == Some(Language::En) {
                edges.add(i..q, raw, Some(Language::En), Kind::Unknown, TUNING.user_word_score, None);
            }
        }

        // 保底：任何按鍵都能原樣輸出，確保一定有解
        edges.add(i..i + 1, key.ch.to_string(), None, Kind::Unknown, TUNING.fallback_score, None);
        edges.out
    }

    /// 使用者打過這個字典外的英文字。只打過一次、又像是英文字後面接著還沒打完的注音
    /// （`createxu`）的，多半是當時判斷錯，不算。
    fn knows_word(&self, word: &str, memory: &UserMemory) -> bool {
        match memory.word_count(word) {
            0 => false,
            1 => !self.trails_bopomofo(word),
            _ => true,
        }
    }

    /// 是不是英文字後面緊接著兩三個鍵的注音。
    pub(crate) fn trails_bopomofo(&self, word: &str) -> bool {
        let keys: Vec<Key> = word.to_lowercase().chars().map(Key::new).collect();
        (2..=3).any(|tail| {
            let Some(at) = keys.len().checked_sub(tail).filter(|&at| at >= 2) else { return false };
            syllable::ordered_symbols(&keys[at..]).is_some_and(|s| self.data.prefix_best(s).is_some()) && self.data.word_score(&raw_text(&keys[..at])).is_some()
        })
    }

    fn best_phrase(&self, readings: &[Syl], reading: &str, memory: &UserMemory) -> Option<(String, f64)> {
        let mut best = self.data.lookup(readings).next()?;
        let top = best.score;
        if let Some(user) = memory.phrases(reading) {
            for entry in self.data.lookup(readings).filter(|e| user.contains_key(&e.text)) {
                let score = entry.score.max(top) + TUNING.user_phrase_bonus;
                if score > best.score {
                    best = Entry { text: entry.text, score };
                }
            }
        }
        Some((best.text, best.score))
    }

    // MARK: Viterbi

    pub(crate) fn best_path(&self, analysis: &Analysis, context: Option<Language>, filter: Filter) -> Option<(Vec<Segment>, f64)> {
        let n = analysis.keys.len();
        if n == 0 {
            return Some((vec![], 0.0));
        }
        let index = |l: Option<Language>| match l {
            Some(Language::Zh) => 1,
            Some(Language::En) => 2,
            None => 0,
        };
        let mut best = vec![[f64::NEG_INFINITY; 3]; n + 1];
        // 回溯：上一個位置、上一個語言、走的是哪條邊
        let mut back: Vec<[Option<(usize, usize, usize)>; 3]> = vec![[None; 3]; n + 1];
        best[0][index(context)] = 0.0;

        for i in 0..n {
            for l in 0..3 {
                if best[i][l] == f64::NEG_INFINITY {
                    continue;
                }
                for (e_index, e) in analysis.edges[i].iter().enumerate() {
                    let chinese = e.language == Some(Language::Zh);
                    let skip = match filter {
                        Filter::None => false,
                        Filter::LastIsChinese => e.range.end == n && !chinese,
                        Filter::ChineseOnly => !chinese,
                        Filter::NonChinese => chinese,
                    };
                    if skip {
                        continue;
                    }
                    let nl = if e.language.is_none() { l } else { index(e.language) };
                    let penalty = if e.language.is_some() && l != 0 && nl != l { TUNING.switch_penalty } else { 0.0 };
                    let glued = i > 0 && l == 2 && nl == 2 && analysis.keys[i - 1].is_letter() && analysis.keys[i].is_letter();
                    let penalty = if glued { TUNING.glued_word_penalty } else { penalty };
                    let score = best[i][l] + e.score - penalty;
                    let j = e.range.end;
                    if score > best[j][nl] {
                        best[j][nl] = score;
                        back[j][nl] = Some((i, l, e_index));
                    }
                }
            }
        }

        // 同分時取前面的語言
        let mut l = 0;
        for candidate in 1..3 {
            if best[n][candidate] > best[n][l] {
                l = candidate;
            }
        }
        let score = best[n][l];
        if score == f64::NEG_INFINITY {
            return None;
        }
        let mut segments = vec![];
        let mut j = n;
        while j > 0 {
            let Some((pi, pl, e_index)) = back[j][l] else { break };
            segments.push(analysis.edges[pi][e_index].clone());
            j = pi;
            l = pl;
        }
        segments.reverse();
        resolve_symbols(&mut segments, context);
        Some((segments, score))
    }

    // MARK: 修正

    /// 每一段是不是「湊不成字詞」，很可能是打錯鍵：
    /// - 字典外又沒學過的英數字串；
    /// - 緊貼著數字的小寫英文（`cl2`、`a88`），連同那個數字；
    /// - 緊貼著中文的小寫英文字、數字或半形標點（`你cl`、`台1`、`局,的`）。
    ///
    /// 還在打的最後一段不算；`settled` 表示當成已經打完，最後一段也照樣檢查。
    pub(crate) fn garbled(&self, keys: &[Key], segments: &[Segment], settled: bool) -> Vec<bool> {
        let memory = self.memory();
        let letters = |s: &Segment| s.language == Some(Language::En) && matches!(s.kind, Kind::Word | Kind::Unknown);
        let chinese = |s: &Segment| s.language == Some(Language::Zh) && !s.is_pending();
        // 前一段與後一段；中間隔著空白就不算相鄰
        let before = |i: usize| i.checked_sub(1).map(|p| &segments[p]).filter(|p| !p.text.ends_with(' '));
        let after = |i: usize| segments.get(i + 1).filter(|_| !segments[i].text.ends_with(' '));
        let beside = |i: usize, test: &dyn Fn(&Segment) -> bool| before(i).is_some_and(test) || after(i).is_some_and(test);
        let flag = |(i, s): (usize, &Segment)| {
            // 最後一個英文字後面只跟著撇號或連字號（hadn'）也還沒打完
            let typing = !settled && !s.text.ends_with(' ') && keys[s.range.end..].iter().all(|k| k.is_word_char() && !k.is_letter());
            match s.kind {
                Kind::Number => beside(i, &letters) || (!typing && beside(i, &chinese)),
                Kind::Unknown if s.language.is_none() => true,
                Kind::Punct => !typing && beside(i, &chinese),
                Kind::Word | Kind::Unknown => {
                    let raw = raw_text(&keys[s.range.clone()]);
                    // 按著 Shift 打的、選過或送出過的，都是刻意的
                    let deliberate = keys[s.range.clone()].iter().any(|k| k.shifted)
                        || memory.word_count(s.text.trim_end()) > 0
                        || memory.language(&raw) == Some(Language::En);
                    if deliberate {
                        false
                    } else if s.kind == Kind::Unknown && !beside(i, &|n| n.kind == Kind::Number) {
                        !(typing && self.data.prefix_score(&raw_text(&keys[s.range.start..])).is_some())
                    } else {
                        !typing && (beside(i, &chinese) || beside(i, &|n| n.kind == Kind::Number))
                    }
                }
                _ => false,
            }
        };
        segments.iter().enumerate().map(flag).collect()
    }

    // MARK: 候選字

    /// 以 `range` 的結尾結束、起點跟目前切法不同的單一音節的字，各種起點輪流排。
    /// `current`：目前最後一個中文音節的起點；不是中文時為 None。
    fn other_syllables(&self, keys: &[Key], range: &Range<usize>, current: Option<usize>) -> Vec<Candidate> {
        let end = range.end;
        // 中文裡比目前短的，只有英文字後面的第一個字才可能是切錯（「levelsu3」的 u3）
        let shorter = current.is_none_or(|start| start == range.start && start > 0 && keys[start - 1].is_letter());
        let shown = current.unwrap_or(range.start);
        let mut ranked: Vec<(usize, Candidate)> = vec![];
        for start in end.saturating_sub(4)..end {
            if start == shown || (start > shown && !shorter) {
                continue;
            }
            let Some((_, syl)) = self.syllable(keys, start).filter(|(e, _)| *e == end) else { continue };
            let entries = self.data.lookup(&[syl]).take(60).filter(|e| e.score > -50.0);
            ranked.extend(entries.enumerate().map(|(rank, entry)| {
                (rank, Candidate { text: entry.text, range: start..end, language: Language::Zh, reading: Some(syl.to_string()), is_symbol: false })
            }));
        }
        ranked.sort_by_key(|(rank, _)| *rank);
        ranked.into_iter().map(|(_, candidate)| candidate).collect()
    }

    /// `syllable_starts`：游標前連續中文音節的起點（由前到後），用來列出以游標結尾的各種長度詞。
    pub(crate) fn candidates(&self, analysis: &Analysis, segment: &Segment, syllable_starts: &[usize]) -> Vec<Candidate> {
        // 單一符號鍵：列出全形、半形與相近的符號
        if let Some(symbols) = self.symbol_candidates(analysis, segment) {
            return symbols;
        }
        let mut list: Vec<Candidate> = vec![];
        let range = segment.range.clone();
        let keys = &analysis.keys;
        let chinese = segment.language == Some(Language::Zh);

        // 另一種語言的解讀；是完整的字詞就排第一，否則排最後
        let mut alternative: Option<(Candidate, bool)> = None;
        let sub = self.analyze(&keys[range.clone()], &[]);
        if chinese {
            if let Some((segments, _)) = self.best_path(&sub, None, Filter::NonChinese) {
                let text = segments.iter().map(|s| s.text.as_str()).collect();
                let is_word = segments.len() == 1 && segments[0].kind == Kind::Word;
                alternative = Some((Candidate { text, range: range.clone(), language: Language::En, reading: None, is_symbol: false }, is_word));
            }
        } else if let Some((segments, _)) = self.best_path(&sub, None, Filter::ChineseOnly) {
            if !segments.iter().any(Segment::is_pending) {
                let text = segments.iter().map(|s| s.text.as_str()).collect();
                let reading = if segments.len() == 1 { segments[0].reading.clone() } else { None };
                alternative = Some((Candidate { text, range: range.clone(), language: Language::Zh, reading, is_symbol: false }, true));
            }
        }
        // 同樣以游標結尾、但起點不同的音節（「xa87」的 87 是啊、a87 是嗎）：
        // 現在不是中文時，多抓幾個鍵的排最前面；已經是中文就排在第一頁後段；其餘排最後
        let mut others = self.other_syllables(keys, &range, syllable_starts.last().copied().filter(|_| chinese));
        if !chinese {
            // 同一種起點裡的順序不變
            others.sort_by_key(|c| c.range.start >= range.start);
        }
        let front = others.iter().take_while(|c| chinese || c.range.start < range.start).count().min(TUNING.other_front);
        let front: Vec<Candidate> = others.drain(..front).collect();
        if !chinese {
            list.extend(front.iter().cloned());
        }
        if let Some((alt, true)) = &alternative {
            list.push(alt.clone());
        }

        if chinese && !segment.is_pending() {
            // 以游標結尾的各種長度詞（長的在前）
            let mut starts: Vec<(usize, Vec<Syl>)> = vec![];
            let mut readings: Vec<Syl> = vec![];
            let skip = syllable_starts.len().saturating_sub(TUNING.max_phrase_syllables);
            for &start in syllable_starts[skip..].iter().rev() {
                let Some((_, syl)) = analysis.syllables.get(start).copied().flatten() else { break };
                readings.insert(0, syl);
                starts.push((start, readings.clone()));
            }
            for (start, readings) in starts.iter().rev() {
                let reading = syllable::join(readings);
                let limit = if readings.len() == 1 { 60 } else { 10 };
                for entry in self.data.lookup(readings).take(limit).filter(|e| e.score > -50.0) {
                    list.push(Candidate { text: entry.text, range: *start..range.end, language: Language::Zh, reading: Some(reading.clone()), is_symbol: false });
                }
            }
            let at = list.len().min(TUNING.literal_slot - front.len());
            list.splice(at..at, front);
            // 原樣按鍵與注音
            let mut literals = vec![Candidate { text: raw_text(&keys[range.clone()]), range: range.clone(), language: Language::En, reading: None, is_symbol: false }];
            let mut symbols = String::new();
            let mut p = range.start;
            while p < range.end {
                let Some((end, syl)) = analysis.syllables[p] else { break };
                syl.write(&mut symbols);
                p = end;
            }
            if !symbols.is_empty() {
                literals.push(Candidate { text: symbols, range: range.clone(), language: Language::Zh, reading: None, is_symbol: false });
            }
            let at = list.len().min(TUNING.literal_slot);
            list.splice(at..at, literals);
        } else if !chinese {
            list.push(Candidate { text: segment.text.clone(), range: range.clone(), language: Language::En, reading: None, is_symbol: false });
            if segment.kind == Kind::Number {
                list.extend(self.number_variants(segment));
            }
        }

        if let Some((alt, false)) = alternative {
            list.push(alt);
        }
        list.extend(others);

        let mut seen = HashSet::new();
        list.retain(|c| seen.insert((c.range.clone(), c.text.clone())));
        list
    }
}

/// Shift+符號：前文是中文就用全形。
fn resolve_symbols(segments: &mut [Segment], context: Option<Language>) {
    let mut last = context;
    for segment in segments {
        if segment.language.is_some() {
            last = segment.language;
        } else if segment.kind == Kind::ShiftedSymbol && last == Some(Language::Zh) {
            if let Some(full) = segment.text.chars().next().and_then(full_width) {
                segment.text = full.to_string();
            }
        }
    }
}
