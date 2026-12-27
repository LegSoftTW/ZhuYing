use std::sync::Arc;

use crate::composer::Composer;
use crate::engine::{backtick_symbol, Engine};
use crate::model::{Candidate, Key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCode {
    /// 會輸出字元的鍵，值是實際打出的字元（已套用 Shift）。
    Char(char),
    Enter,
    Tab,
    Backspace,
    Delete,
    Escape,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Other,
}

#[derive(Clone, Copy, Debug)]
pub struct KeyEvent {
    pub code: KeyCode,
    pub shift: bool,
    /// 按著 Control、Option／Alt、Command／Win 其中之一。
    pub modifier: bool,
    pub caps_lock: bool,
    /// 數字鍵盤上會輸出字元的鍵。
    pub keypad: bool,
}

impl KeyEvent {
    pub fn new(code: KeyCode) -> KeyEvent {
        KeyEvent { code, shift: false, modifier: false, caps_lock: false, keypad: false }
    }
}

/// 使用者在輸入法選單裡調整的習慣。
#[derive(Clone, Copy)]
pub struct Options {
    /// 組字時顯示推薦詞與打錯鍵的修正，按 Tab 接受。
    pub suggestions: bool,
    /// 短按 Shift 切換英數模式。
    pub shift_toggles_english: bool,
}

pub struct Marked {
    pub text: String,
    /// 游標位置（UTF-16 offset）。
    pub cursor: usize,
}

/// 候選窗目前這一頁。
pub struct CandidateView {
    pub items: Vec<String>,
    /// 選取的項目在這一頁的索引。
    pub selected: usize,
    pub page: usize,
    pub pages: usize,
}

/// 處理一次事件後外殼要做的事，依欄位順序套用。
#[derive(Default)]
pub struct Update {
    /// 按鍵已處理，不要再交給 app。
    pub handled: bool,
    /// 要送進文件的文字（取代目前的組字區）。
    pub commit: String,
    /// 組字區的新內容；None 表示不用動，空字串表示清掉。
    pub marked: Option<Marked>,
    /// 候選窗；None 表示關掉。
    pub candidates: Option<CandidateView>,
    /// 游標旁氣泡的文字（打錯鍵的修正，或推薦的補完），按 Tab 接受；None 表示不顯示。
    pub suggestion: Option<String>,
    /// 剛切換模式，在游標旁短暫顯示。
    pub badge: Option<&'static str>,
}

const PAGE_SIZE: usize = 9;
const SHIFT_TAP_LIMIT: f64 = 0.4;
const RECENT_CHARS: usize = 64;

enum CandidateAction {
    Hide,
    Move(isize),
    Page(isize),
    Select(usize),
}

enum Edit {
    Commit,
    Clear,
    Backspace,
    Left,
    Right,
    Home,
    End,
    Accept,
    ShowCandidates,
    Ignore,
}

enum Action {
    /// 不處理，按鍵交還給 app。
    Pass,
    /// 先送出組字區，按鍵再交還給 app。
    CommitAndPass,
    Candidate(CandidateAction),
    Edit(Edit),
    /// 接受外掛預測的續寫。
    AcceptPrediction,
    Insert(Key),
}

/// 一個輸入對象（一個 app 的文字欄位）的按鍵流程。
pub struct Session {
    engine: Arc<Engine>,
    /// 輸入對象所屬的 app，英數模式每個 app 各自記住；不分 app 的外殼是空字串。
    app: String,
    composer: Composer,
    candidates: Vec<Candidate>,
    selected: usize,
    options: Options,
    /// 最近送出的文字，給續寫預測當前文。
    recent: String,
    prediction: Option<String>,
}

impl Session {
    pub fn new(engine: Arc<Engine>) -> Session {
        Session {
            composer: Composer::new(engine.clone()),
            engine,
            app: String::new(),
            candidates: vec![],
            selected: 0,
            options: Options { suggestions: true, shift_toggles_english: true },
            recent: String::new(),
            prediction: None,
        }
    }

    pub fn composer(&self) -> &Composer {
        &self.composer
    }

    pub fn set_options(&mut self, options: Options) {
        self.options = options;
        self.composer.suggests_completions = options.suggestions;
    }

    /// 輸入對象取得焦點：游標可能已經在別處，前文不再可靠。
    /// 這個 app 停在跟上一個 app 不同的模式時，回傳要顯示的提示。
    pub fn activate(&mut self, app: &str) -> Option<Update> {
        self.engine.memory().refresh();
        self.recent.clear();
        self.prediction = None;
        self.app = app.to_string();
        let english = self.english_only();
        let shown = std::mem::replace(&mut self.engine.shared().shown_english, english);
        (shown != english).then(|| Update { badge: Some(mode_badge(english)), ..Update::default() })
    }

    /// 用滑鼠點候選窗這一頁的第幾個。
    pub fn pick_candidate(&mut self, index: usize) -> Option<Update> {
        let index = self.selected / PAGE_SIZE * PAGE_SIZE + index;
        (index < self.candidates.len()).then(|| self.apply_candidate(CandidateAction::Select(index), Update { handled: true, ..Update::default() }))
    }

    /// 用滾輪翻候選窗。
    pub fn page_candidates(&mut self, delta: isize) -> Option<Update> {
        (!self.candidates.is_empty()).then(|| self.apply_candidate(CandidateAction::Page(delta), Update { handled: true, ..Update::default() }))
    }

    /// 這個按鍵會不會被輸入法吃掉（不改變任何狀態）。
    pub fn test_key(&self, event: &KeyEvent) -> bool {
        !matches!(self.decide(event), Action::Pass | Action::CommitAndPass)
    }

    pub fn handle_key(&mut self, event: &KeyEvent) -> Update {
        self.engine.shared().shift_down_at = None;
        let action = self.decide(event);
        if !matches!(action, Action::Candidate(_)) {
            self.candidates.clear();
        }
        let mut update = Update { handled: true, ..Update::default() };
        match action {
            Action::Pass | Action::CommitAndPass => {
                update.handled = false;
                update.commit = self.composer.commit_all();
                self.remember(&update.commit);
                // 交還給 app 的按鍵只認得出單純的字元，其他的都可能移動游標
                match event.code {
                    KeyCode::Char(c) if !event.modifier && !self.english_only() => self.remember(&c.to_string()),
                    _ => self.recent.clear(),
                }
                return self.finish(update, false);
            }
            Action::Candidate(action) => return self.apply_candidate(action, update),
            Action::Edit(edit) => match edit {
                Edit::Commit => {
                    update.commit = self.composer.commit_all();
                    self.remember(&update.commit);
                    return self.finish(update, false);
                }
                Edit::Clear => self.composer.clear(),
                Edit::Backspace => self.composer.backspace(),
                Edit::Left => self.composer.move_left(),
                Edit::Right => self.composer.move_right(),
                Edit::Home => self.composer.move_to_start(),
                Edit::End => self.composer.move_to_end(),
                Edit::Accept => {
                    if !self.composer.accept_correction() {
                        if self.composer.suggestion().is_none() && self.prediction.is_some() {
                            return self.accept_prediction(update);
                        }
                        self.composer.accept_suggestion();
                        update.commit = self.composer.commit_overflow();
                    }
                }
                Edit::ShowCandidates => {
                    self.candidates = self.composer.candidates();
                    self.selected = 0;
                    return self.finish(update, false);
                }
                Edit::Ignore => {}
            },
            Action::AcceptPrediction => return self.accept_prediction(update),
            Action::Insert(key) => {
                // 組字區只有符號時，打下一個字就先送出符號
                if self.composer.is_symbol_only() {
                    update.commit = self.composer.commit_all();
                }
                self.composer.insert(key);
                if key.ch == ' ' && self.composer.should_commit_after_space() {
                    update.commit += &self.composer.commit_all();
                    self.remember(&update.commit);
                    return self.finish(update, false);
                }
                update.commit += &self.composer.commit_overflow();
            }
        }
        self.remember(&update.commit);
        self.finish(update, true)
    }

    fn apply_candidate(&mut self, action: CandidateAction, mut update: Update) -> Update {
        let count = self.candidates.len() as isize;
        let page_start = (self.selected / PAGE_SIZE * PAGE_SIZE) as isize;
        match action {
            CandidateAction::Hide => self.candidates.clear(),
            CandidateAction::Move(delta) => self.selected = (self.selected as isize + delta).clamp(0, count - 1) as usize,
            CandidateAction::Page(delta) => {
                let start = page_start + delta * PAGE_SIZE as isize;
                if (0..count).contains(&start) {
                    self.selected = start as usize;
                }
            }
            CandidateAction::Select(index) => {
                let candidate = self.candidates[index].clone();
                self.candidates.clear();
                self.composer.select(&candidate);
                // 只有符號時，選好就直接送出
                if self.composer.is_symbol_only() {
                    update.commit = self.composer.commit_all();
                    self.remember(&update.commit);
                    return self.finish(update, false);
                }
                return self.finish(update, true);
            }
        }
        self.finish(update, false)
    }

    /// 單獨按下 Shift（沒有同時按著其他修飾鍵）。
    pub fn shift_down(&mut self, time: f64) {
        self.engine.shared().shift_down_at = Some(time);
    }

    /// 放開 Shift。中間沒按其他鍵、也夠快，就切換英數模式；沒切換時回傳 None。
    pub fn shift_up(&mut self, time: f64) -> Option<Update> {
        let down = self.engine.shared().shift_down_at.take();
        if !self.options.shift_toggles_english || !down.is_some_and(|down| time - down < SHIFT_TAP_LIMIT) {
            return None;
        }
        let mut update = self.commit();
        let english = !self.english_only();
        self.engine.set_english_only(&self.app, english);
        self.recent.clear();
        update.badge = Some(mode_badge(english));
        Some(update)
    }

    /// 送出整個組字區（失去焦點、切換輸入法時）。
    pub fn commit(&mut self) -> Update {
        self.candidates.clear();
        let update = Update { commit: self.composer.commit_all(), ..Update::default() };
        self.remember(&update.commit);
        self.finish(update, false)
    }

    fn english_only(&self) -> bool {
        self.engine.english_only(&self.app)
    }

    fn decide(&self, event: &KeyEvent) -> Action {
        if self.english_only() {
            return Action::Pass;
        }
        // 數字鍵盤一律輸出原字元，也不拿來選候選字
        if event.keypad {
            return Action::CommitAndPass;
        }
        if !self.candidates.is_empty() {
            if let Some(action) = self.candidate_action(event.code) {
                return Action::Candidate(action);
            }
        }
        if event.modifier || event.caps_lock {
            return Action::CommitAndPass;
        }
        // 只有符號時先標示著：↓ 換成其他符號，Enter 送出、Backspace 刪掉、Esc 清掉，跟組字時一樣；
        // 按其他鍵就先送出符號，再當作組字區是空的照常處理這個鍵
        let symbol_edit = matches!(event.code, KeyCode::Down | KeyCode::Enter | KeyCode::Backspace | KeyCode::Escape);
        let empty = self.composer.is_empty() || (self.composer.is_symbol_only() && !symbol_edit);
        if !empty {
            if let Some(edit) = edit_for(event.code) {
                return Action::Edit(edit);
            }
        } else if event.code == KeyCode::Tab && self.prediction.is_some() {
            return Action::AcceptPrediction;
        }
        let c = match event.code {
            KeyCode::Char(c) if (' '..='~').contains(&c) => c,
            _ => return Action::CommitAndPass,
        };
        let key = Key { ch: c, shifted: event.shift && c != ' ' };
        let composable = key.shifted || c == ' ' || c.is_ascii_lowercase() || c.is_ascii_digit() || ",./;-'`".contains(c);
        if !composable && !(self.composer.awaits_symbol() && backtick_symbol(c).is_some()) {
            return Action::CommitAndPass;
        }
        if empty && c == ' ' {
            return Action::Pass;
        }
        // Shift 符號也進組字區（依前文決定全形或半形），才能按 ↓ 換成其他符號
        Action::Insert(key)
    }

    /// 候選窗開著時的按鍵；不處理的鍵回傳 None，關掉候選窗後照常處理。
    fn candidate_action(&self, code: KeyCode) -> Option<CandidateAction> {
        Some(match code {
            KeyCode::Escape => CandidateAction::Hide,
            KeyCode::Up => CandidateAction::Move(-1),
            KeyCode::Down => CandidateAction::Move(1),
            KeyCode::Left | KeyCode::PageUp => CandidateAction::Page(-1),
            KeyCode::Right | KeyCode::PageDown => CandidateAction::Page(1),
            KeyCode::Enter | KeyCode::Char(' ') => CandidateAction::Select(self.selected),
            KeyCode::Char(c) => {
                // 1–9 選這一頁的第幾個
                let number = c.to_digit(10).filter(|n| (1..=PAGE_SIZE as u32).contains(n))? as usize;
                let index = self.selected / PAGE_SIZE * PAGE_SIZE + number - 1;
                CandidateAction::Select((index < self.candidates.len()).then_some(index)?)
            }
            _ => return None,
        })
    }

    fn accept_prediction(&mut self, mut update: Update) -> Update {
        let prediction = self.prediction.take().unwrap_or_default();
        update.commit = self.composer.commit_all() + &prediction;
        self.remember(&update.commit);
        self.finish(update, false)
    }

    fn remember(&mut self, committed: &str) {
        if committed.is_empty() {
            return;
        }
        self.recent.push_str(committed);
        let extra = self.recent.chars().count().saturating_sub(RECENT_CHARS);
        if let Some((cut, _)) = self.recent.char_indices().nth(extra) {
            self.recent.drain(..cut);
        }
    }

    /// 外掛預測的續寫：內建的詞庫補完沒有推薦時才問。
    fn predict(&self) -> Option<String> {
        if !self.options.suggestions || self.english_only() {
            return None;
        }
        let predictor = self.engine.predictor()?;
        let (text, cursor) = self.composer.display();
        let before = format!("{}{}", self.recent, text);
        if before.is_empty() || cursor != text.encode_utf16().count() {
            return None;
        }
        predictor.predict(&before).filter(|p| !p.is_empty())
    }

    fn finish(&mut self, mut update: Update, marked: bool) -> Update {
        if marked {
            let (text, cursor) = self.composer.display();
            update.marked = Some(Marked { text, cursor });
        }
        self.prediction = None;
        if self.candidates.is_empty() {
            // 有打錯的鍵先提修正，沒有才推薦補完
            let correction = self.composer.correction().map(|c| c.text);
            update.suggestion = correction.or_else(|| self.composer.suggestion().map(|s| s.completed().to_string()));
            if update.suggestion.is_none() {
                self.prediction = self.predict();
                update.suggestion = self.prediction.clone();
            }
        } else {
            let start = self.selected / PAGE_SIZE * PAGE_SIZE;
            let end = (start + PAGE_SIZE).min(self.candidates.len());
            update.candidates = Some(CandidateView {
                items: self.candidates[start..end].iter().map(|c| c.text.clone()).collect(),
                selected: self.selected - start,
                page: start / PAGE_SIZE,
                pages: self.candidates.len().div_ceil(PAGE_SIZE),
            });
        }
        update
    }
}

/// 切換模式時短暫顯示的字。
fn mode_badge(english: bool) -> &'static str {
    if english {
        "A"
    } else {
        "注"
    }
}

/// 組字區有內容時的編輯鍵。
fn edit_for(code: KeyCode) -> Option<Edit> {
    Some(match code {
        KeyCode::Enter => Edit::Commit,
        KeyCode::Escape => Edit::Clear,
        KeyCode::Backspace => Edit::Backspace,
        KeyCode::Left => Edit::Left,
        KeyCode::Right => Edit::Right,
        KeyCode::Home => Edit::Home,
        KeyCode::End => Edit::End,
        KeyCode::Tab => Edit::Accept,
        KeyCode::Down => Edit::ShowCandidates,
        KeyCode::Up | KeyCode::Delete | KeyCode::PageUp | KeyCode::PageDown => Edit::Ignore,
        _ => return None,
    })
}

impl Engine {
    /// 這個 app 是不是在英數模式：按鍵全部原樣輸出。
    pub fn english_only(&self, app: &str) -> bool {
        self.shared().english_apps.contains(app)
    }

    /// 切換這個 app 的模式；有名字的 app 會記到下次。
    pub fn set_english_only(&self, app: &str, english: bool) {
        {
            let mut shared = self.shared();
            shared.shown_english = english;
            if english {
                shared.english_apps.insert(app.to_string());
            } else {
                shared.english_apps.remove(app);
            }
        }
        if !app.is_empty() {
            self.memory().record_mode(app, english);
        }
    }

    /// 所有 app 都回到自動判斷。
    pub fn reset_english_only(&self) {
        let apps = std::mem::take(&mut self.shared().english_apps);
        for app in apps {
            self.set_english_only(&app, false);
        }
    }

    /// 按了滑鼠或其他修飾鍵：這次按 Shift 不算單獨短按。
    pub fn cancel_shift(&self) {
        self.shared().shift_down_at = None;
    }
}
