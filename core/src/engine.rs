use std::collections::HashSet;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

use crate::data::{char_code, word_code, Data, NUMBER_WORD};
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
    /// 英文後面的數字（Room204）多半真的是數字
    pub number_after_english: f64,
    /// 數字後面的中文詞不常接在數字後面時扣分；是量詞時，前後詞的加分再放大這個比例
    pub number_plain_penalty: f64,
    pub number_measure_boost: f64,
    /// a、i 以外的單一字母很少單獨當英文字
    pub single_letter_penalty: f64,
    pub punct_score: f64,
    /// 前面不是英文字的半形標點（「. 」多半是歐）
    pub stray_punct_penalty: f64,
    /// 字典外的英數字串
    pub unknown_base: f64,
    pub unknown_per_char: f64,
    /// 使用者打過的字典外英文字
    pub user_word_score: f64,
    /// 還沒打聲調的注音
    pub pending_penalty: f64,
    /// 還沒打完的英文字
    pub prefix_penalty: f64,
    /// 每個字詞扣一點分，讓能湊成詞的不要拆成單字
    pub word_penalty: f64,
    /// 相鄰的兩段中文合起來明明有詞，卻拆開來、又不是常見的前後搭配
    pub broken_word_penalty: f64,
    /// 兩個單字相鄰，又不是常見的前後搭配
    pub loose_chars_penalty: f64,
    /// 同一個讀音最多考慮幾個單字、幾個詞
    pub char_choices: usize,
    pub phrase_choices: usize,
    /// 使用者選過的詞；詞庫沒有的（人名）至少有 user_phrase_floor 分
    pub user_phrase_bonus: f64,
    pub user_phrase_floor: f64,
    /// 使用者選過的單字，不管前後文都稍微優先
    pub user_char_bonus: f64,
    /// 使用者選過的字詞，前面或後面的字又跟當時一樣
    pub user_pair_bonus: f64,
    pub user_language_bonus: f64,
    pub pin_score: f64,
    pub fallback_score: f64,
    pub ambiguity_margin: f64,
    pub number_margin: f64,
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
    space_score: -2.5,
    number_base: -3.0,
    number_per_digit: -0.6,
    number_after_english: 1.0,
    number_plain_penalty: 1.0,
    number_measure_boost: 0.5,
    single_letter_penalty: 1.5,
    punct_score: -2.5,
    stray_punct_penalty: 2.0,
    unknown_base: -6.0,
    unknown_per_char: -0.4,
    user_word_score: -4.0,
    pending_penalty: 0.5,
    prefix_penalty: 0.8,
    word_penalty: 0.4,
    broken_word_penalty: 1.0,
    loose_chars_penalty: 0.3,
    char_choices: 12,
    phrase_choices: 6,
    user_phrase_bonus: 0.35,
    user_phrase_floor: -4.0,
    user_char_bonus: 0.35,
    user_pair_bonus: 3.0,
    user_language_bonus: 3.0,
    pin_score: 100.0,
    fallback_score: -20.0,
    ambiguity_margin: 2.0,
    number_margin: 6.0,
    max_phrase_syllables: 6,
    max_word_length: 30,
    literal_slot: 7,
    other_front: 4,
    suggest_min_letters: 3,
    suggest_min_suffix: 2,
    suggest_max_drop: 0.7,
    suggest_min_score: -6.5,
    correct_reach: 3,
    correct_margin: 6.0,
    correct_min_letters: 4,
    correct_min_word: -5.0,
};

/// 同一個程序裡所有輸入對象共用的狀態。
#[derive(Default)]
pub(crate) struct Shared {
    /// 目前是英數模式（按鍵全部原樣輸出）的 app；不分 app 的外殼用空字串。
    pub english_apps: HashSet<String>,
    /// 最近取得焦點的 app 是不是英數模式，換到不同模式的 app 時要提示。
    pub shown_english: bool,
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

/// 不會是前面注音的聲調：至少兩位數，或不是聲調鍵。
fn is_plain_number(text: &str) -> bool {
    text.chars().take(2).filter(char::is_ascii_digit).count() == 2 || !text.starts_with(['3', '4', '6', '7'])
}

/// 接在動詞後面的詞：受詞還是要看動詞（「檢查一下程式」看「檢查→程式」）。
const VERB_ENDINGS: [&str; 3] = ["一下", "了", "過"];

/// 分析時要考慮多少同音字詞。
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Depth {
    /// 每個讀音考慮好幾個字詞，由前後文決定
    Full,
    /// 每個讀音只看最常用的，一次要比較很多種打法時用
    Quick,
}

/// 走到某個位置的一種走法。
struct Node {
    score: f64,
    language: usize,
    /// 最後一個詞、它的最後一個字的代碼
    code: u32,
    last: u32,
    /// 最後一個詞是 VERB_ENDINGS 時，它前面那個詞的代碼
    verb: u32,
    /// 最後一段是不是單獨一個中文字
    single: bool,
    /// 上一個位置、那裡的第幾種走法、走的是哪條邊
    back: (usize, usize, usize),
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
    out: Vec<Segment>,
}

impl Edges<'_> {
    fn add(&mut self, range: Range<usize>, text: String, language: Option<Language>, kind: Kind, score: f64, reading: Option<String>) {
        let mut score = score;
        if language.is_some() && !matches!(kind, Kind::Bopomofo | Kind::Phrase) && self.memory.language(self.keys, range.clone()) == language {
            score += TUNING.user_language_bonus;
        }
        if matches!(kind, Kind::Phrase | Kind::Word | Kind::Unknown | Kind::Bopomofo) {
            score -= TUNING.word_penalty;
        }
        let code = match kind {
            Kind::Phrase => word_code(&text),
            Kind::Number => word_code(NUMBER_WORD),
            _ => 0,
        };
        self.out.push(Segment { range, text, language, kind, reading, score, code });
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
        let shared = Shared { english_apps: memory.english_apps().clone(), ..Shared::default() };
        Engine { data, memory: Mutex::new(memory), shared: Mutex::new(shared), predictor: RwLock::new(None) }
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

    pub(crate) fn analyze(&self, keys: &[Key], pins: &[Segment], depth: Depth) -> Analysis {
        let n = keys.len();
        let locked = locked_keys(keys);
        let syllables: Vec<_> = (0..n).map(|i| self.syllable(keys, i).filter(|(end, _)| !locked[i..*end].contains(&true))).collect();
        let memory = self.memory();
        let mut edges: Vec<Vec<Segment>> = (0..n).map(|i| self.make_edges(keys, i, &syllables, &locked, &memory, depth)).collect();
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

    fn make_edges(&self, keys: &[Key], i: usize, syllables: &[Option<(usize, Syl)>], locked: &[bool], memory: &UserMemory, depth: Depth) -> Vec<Segment> {
        let n = keys.len();
        let key = keys[i];
        let mut edges = Edges { keys, memory, out: vec![] };

        // 中文詞。學過「g4 是中文」時，含有這個音節的詞（城市）也一樣加分，才不會把詞拆開。
        // 音節其實是更長音節的結尾時（「a87」嗎 裡的「87」），學過的說的不是這種情況，
        // 不能拿來把前面的鍵拆出去
        let is_tail = |start: usize, end: usize| (start.saturating_sub(3)..start).any(|s| syllables[s].is_some_and(|(e, _)| e == end));
        let mut starts: Vec<usize> = vec![];
        let mut learned = 0.0;
        let mut pos = i;
        let mut readings: Vec<Syl> = vec![];
        while readings.len() < TUNING.max_phrase_syllables && pos < n {
            let Some((end, syl)) = syllables[pos] else { break };
            readings.push(syl);
            if !is_tail(pos, end) {
                starts.push(pos);
            }
            pos = end;
            learned += starts.iter().filter(|&&start| memory.language(keys, start..pos) == Some(Language::Zh)).count() as f64 * TUNING.user_language_bonus;
            let reading = syllable::join(&readings);
            for (text, score) in self.phrases(&readings, &reading, memory, &keys[i..pos], i == 0 && pos == n, depth) {
                edges.add(i..pos, text, Some(Language::Zh), Kind::Phrase, score + learned, Some(reading.clone()));
            }
        }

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
            if memory.language(keys, i..q) == Some(Language::En) {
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

    /// 這個讀音要考慮的字詞與分數。`alone`：組字區裡只有這些音節。
    fn phrases(&self, readings: &[Syl], reading: &str, memory: &UserMemory, keys: &[Key], alone: bool, depth: Depth) -> Vec<(String, f64)> {
        let single = readings.len() == 1;
        let limit = match depth {
            Depth::Quick => 1,
            Depth::Full if single => TUNING.char_choices,
            Depth::Full => TUNING.phrase_choices,
        };
        let mut list: Vec<(String, f64)> = self.data.lookup(readings).take(limit).map(|e| (e.text, e.score)).collect();
        let top = list.first().map(|e| e.1);
        let mut raise = |text: &str, score: &dyn Fn(f64) -> f64| {
            let at = list.iter().position(|e| e.0 == text).or_else(|| {
                // 詞庫裡排在後面的，或詞庫沒有的（使用者選字組成的詞）
                let known = self.data.lookup(readings).find(|e| e.text == text).map(|e| e.score);
                list.push((text.to_string(), known.or((!single).then_some(TUNING.user_phrase_floor))?));
                Some(list.len() - 1)
            });
            if let Some(at) = at {
                list[at].1 = score(list[at].1);
            }
        };
        let first = |score: f64| score.max(top.unwrap_or(score)) + TUNING.user_phrase_bonus;
        if let Some(text) = memory.preferred(reading) {
            if single {
                // 「56」也可能是數字，選過一次「直」不代表到處都是
                if !keys.iter().all(|k| k.is_digit()) {
                    raise(text, &|score| score + TUNING.user_char_bonus);
                }
            } else {
                raise(text, &|score| first(score.max(TUNING.user_phrase_floor)));
            }
        }
        if let Some(text) = memory.alone(reading).filter(|_| alone && single) {
            raise(text, &first);
        }
        if depth == Depth::Quick {
            list.sort_by(|a, b| b.1.total_cmp(&a.1));
            list.truncate(1);
        }
        list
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
        let memory = self.memory();
        let number = word_code(NUMBER_WORD);
        let phrases = analysis.edges.iter().flatten().filter(|e| e.kind == Kind::Phrase);
        let words: HashSet<Range<usize>> = phrases.filter(|e| e.text.chars().nth(1).is_some()).map(|e| e.range.clone()).collect();
        let mut nodes: Vec<Vec<Node>> = (0..=n).map(|_| vec![]).collect();
        nodes[0].push(Node { score: 0.0, language: index(context), code: 0, last: 0, verb: 0, single: false, back: (0, 0, 0) });

        for i in 0..n {
            if nodes[i].is_empty() {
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
                let phrase = e.kind == Kind::Phrase;
                let single = phrase && e.text.chars().nth(1).is_none();
                let first = e.text.chars().next().map_or(0, char_code);
                // 走過這條邊之後是每種語言時，各自最好的前一步；有語言的邊只會有一種
                let mut best: [Option<(f64, usize)>; 3] = [None; 3];
                for (p_index, p) in nodes[i].iter().enumerate() {
                    let l = p.language;
                    let nl = if e.language.is_none() { l } else { index(e.language) };
                    let mut score = p.score + e.score;
                    if i > 0 && l == 2 && nl == 2 && analysis.keys[i - 1].is_letter() && analysis.keys[i].is_letter() {
                        score -= TUNING.glued_word_penalty;
                    } else if e.language.is_some() && l != 0 && nl != l {
                        score -= TUNING.switch_penalty;
                    }
                    if e.kind == Kind::Punct && (l != 2 || i == 0 || analysis.keys[i - 1].is_space()) {
                        score -= TUNING.stray_punct_penalty;
                    }
                    if e.kind == Kind::Number && l == 2 && is_plain_number(&e.text) {
                        score += TUNING.number_after_english;
                    }
                    if e.code != 0 && p.code != 0 {
                        let mut gain = self.data.context(p.code, e.code);
                        if p.verb != 0 {
                            gain = gain.max(self.data.context(p.verb, e.code));
                        }
                        score += gain;
                        if p.code == number && phrase {
                            score += if gain > 0.0 { gain * TUNING.number_measure_boost } else { -TUNING.number_plain_penalty };
                        } else if phrase && gain == 0.0 {
                            if single && p.single {
                                score -= TUNING.loose_chars_penalty;
                            }
                            if words.contains(&(p.back.0..e.range.end)) {
                                score -= TUNING.broken_word_penalty;
                            }
                        }
                        if memory.has_pair(p.last, e.code) || memory.has_pair(p.code, first) {
                            score += TUNING.user_pair_bonus;
                        }
                    }
                    if best[nl].is_none_or(|b| score > b.0) {
                        best[nl] = Some((score, p_index));
                    }
                }
                let last = e.text.chars().next_back().map_or(0, char_code);
                for (language, found) in best.into_iter().enumerate() {
                    if let Some((score, p_index)) = found {
                        let verb = if VERB_ENDINGS.contains(&e.text.as_str()) { nodes[i][p_index].code } else { 0 };
                        nodes[e.range.end].push(Node { score, language, code: e.code, last, verb, single, back: (i, p_index, e_index) });
                    }
                }
            }
        }

        // 同分時取先找到的
        let (mut at, mut node) = (n, 0);
        for (candidate, found) in nodes[n].iter().enumerate() {
            if found.score > nodes[n][node].score {
                node = candidate;
            }
        }
        let score = nodes[n].get(node)?.score;
        let mut segments = vec![];
        while at > 0 {
            let (previous, p_index, e_index) = nodes[at][node].back;
            segments.push(analysis.edges[previous][e_index].clone());
            (at, node) = (previous, p_index);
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
                    // 按著 Shift 打的、選過或送出過的，都是刻意的
                    let deliberate = keys[s.range.clone()].iter().any(|k| k.shifted)
                        || memory.word_count(s.text.trim_end()) > 0
                        || memory.language(keys, s.range.clone()) == Some(Language::En);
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
    /// `current`：目前最後一個中文音節的起點；不是中文時為 None，這時也列出起點相同的（「56」的直、值）。
    fn other_syllables(&self, keys: &[Key], range: &Range<usize>, current: Option<usize>) -> Vec<Candidate> {
        let end = range.end;
        // 中文裡比目前短的，只有英文字後面的第一個字才可能是切錯（「levelsu3」的 u3）
        let shorter = current.is_none_or(|start| start == range.start && start > 0 && keys[start - 1].is_letter());
        let shown = current.unwrap_or(range.start);
        let mut ranked: Vec<(usize, Candidate)> = vec![];
        for start in end.saturating_sub(4)..end {
            if (start == shown && current.is_some()) || (start > shown && !shorter) {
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
        let sub = self.analyze(&keys[range.clone()], &[], Depth::Full);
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
                // 使用者自己選字組成的詞（人名）
                if readings.len() > 1 {
                    let memory = self.memory();
                    list.extend(memory.chosen(&reading).map(|text| Candidate { text: text.into(), range: *start..range.end, language: Language::Zh, reading: Some(reading.clone()), is_symbol: false }));
                }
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
