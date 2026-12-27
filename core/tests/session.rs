//! 按鍵流程：外殼交進來的按鍵事件，與交回去要更新的畫面。

mod support;

use std::sync::Arc;

use support::{dachen, engine};
use zhuying_core::{KeyCode, KeyEvent, Options, Predictor, Session, Update, UserMemory};

fn session() -> Session {
    Session::new(engine())
}

fn event(c: char) -> KeyEvent {
    let shift = c.is_uppercase() || "<>?:\"{}|~!@#$%^&*()_+".contains(c);
    KeyEvent { shift, ..KeyEvent::new(KeyCode::Char(c)) }
}

fn press(session: &mut Session, code: KeyCode) -> Update {
    session.handle_key(&KeyEvent::new(code))
}

/// 逐鍵打字；回傳（送出的文字、最後一次的更新）。
fn type_keys(session: &mut Session, text: &str) -> (String, Update) {
    let mut committed = String::new();
    let mut last = Update::default();
    for c in text.chars() {
        last = session.handle_key(&event(c));
        committed += &last.commit;
    }
    (committed, last)
}

fn marked(update: &Update) -> Option<&str> {
    update.marked.as_ref().map(|m| m.text.as_str())
}

#[test]
fn composes_and_commits() {
    let mut s = session();
    let (committed, update) = type_keys(&mut s, "su3cl3");
    assert!(update.handled && committed.is_empty());
    assert_eq!(marked(&update), Some("你好"));
    assert_eq!(update.marked.as_ref().map(|m| m.cursor), Some(2));
    // Enter 送出，組字區交給送出的文字取代
    let update = press(&mut s, KeyCode::Enter);
    assert!(update.handled && update.marked.is_none());
    assert_eq!(update.commit, "你好");
    // 組字區空了，Enter 與空白都交還給 app
    assert!(!press(&mut s, KeyCode::Enter).handled);
    assert!(!s.handle_key(&event(' ')).handled);
}

#[test]
fn english_word_commits_on_space() {
    let mut s = session();
    let (committed, update) = type_keys(&mut s, "hello ");
    assert_eq!(committed, "hello ");
    assert!(update.handled && update.marked.is_none() && s.composer().is_empty());
}

#[test]
fn editing_keys() {
    let mut s = session();
    type_keys(&mut s, "su3cl3");
    assert_eq!(marked(&press(&mut s, KeyCode::Backspace)), Some("你ㄏㄠ"));
    assert_eq!(press(&mut s, KeyCode::Left).marked.map(|m| m.cursor), Some(1));
    // 用不到的鍵吃掉，不讓它跑到 app 把組字區弄亂
    assert!(press(&mut s, KeyCode::Up).handled);
    let update = press(&mut s, KeyCode::Escape);
    assert_eq!(marked(&update), Some(""));
    assert!(s.composer().is_empty());
}

#[test]
fn shifted_symbol_without_composition() {
    let mut s = session();
    // 沒有前文時是半形，先標示著
    let update = s.handle_key(&event('?'));
    assert!(update.handled && update.commit.is_empty());
    assert_eq!(marked(&update), Some("?"));
    // 打下一個字就先送出符號
    let (committed, update) = type_keys(&mut s, "su");
    assert_eq!(committed, "?");
    assert_eq!(marked(&update), Some("ㄋㄧ"));
    press(&mut s, KeyCode::Escape);
    // 前文是中文時是全形；標示著的符號跟組字時一樣，Enter 只送出符號，不交給 app
    type_keys(&mut s, "su3");
    press(&mut s, KeyCode::Enter);
    assert_eq!(marked(&s.handle_key(&event('?'))), Some("？"));
    let update = press(&mut s, KeyCode::Enter);
    assert!(update.handled && update.marked.is_none());
    assert_eq!(update.commit, "？");
    // 再按一次 Enter 才交給 app
    assert!(!press(&mut s, KeyCode::Enter).handled);
    // Backspace 刪掉、Esc 清掉標示著的符號，不送出
    s.handle_key(&event('?'));
    let update = press(&mut s, KeyCode::Backspace);
    assert!(update.handled && update.commit.is_empty() && s.composer().is_empty());
    s.handle_key(&event('?'));
    let update = press(&mut s, KeyCode::Escape);
    assert!(update.handled && update.commit.is_empty() && s.composer().is_empty());
}

#[test]
fn symbol_candidate_window() {
    let mut s = session();
    type_keys(&mut s, "su3");
    press(&mut s, KeyCode::Enter);
    type_keys(&mut s, ">");
    // ↓ 列出可以換的符號，選好就直接送出
    let view = press(&mut s, KeyCode::Down).candidates.expect("要開候選窗");
    assert_eq!(view.items[..2], ["。", ">"]);
    let update = s.handle_key(&event('2'));
    assert!(update.candidates.is_none() && s.composer().is_empty());
    assert_eq!(update.commit, ">");
    assert_eq!(marked(&update), None);
}

#[test]
fn backtick_symbol_waits_for_next_key() {
    let mut s = session();
    let (committed, update) = type_keys(&mut s, "`,");
    assert!(committed.is_empty());
    assert_eq!(marked(&update), Some("，"));
    // 空白：送出符號，空白交給 app
    let update = s.handle_key(&event(' '));
    assert!(!update.handled);
    assert_eq!(update.commit, "，");
    assert!(s.composer().is_empty());
}

#[test]
fn passes_through_shortcuts_and_keypad() {
    let mut s = session();
    type_keys(&mut s, "su3");
    // 快捷鍵：先送出組字區，按鍵再交給 app
    let update = s.handle_key(&KeyEvent { modifier: true, ..KeyEvent::new(KeyCode::Char('v')) });
    assert!(!update.handled);
    assert_eq!(update.commit, "你");
    // 數字鍵盤一律輸出數字
    type_keys(&mut s, "su");
    let update = s.handle_key(&KeyEvent { keypad: true, ..KeyEvent::new(KeyCode::Char('3')) });
    assert!(!update.handled);
    assert_eq!(update.commit, "su");
    // Caps Lock 亮著時不組字
    assert!(!s.handle_key(&KeyEvent { caps_lock: true, ..KeyEvent::new(KeyCode::Char('A')) }).handled);
}

#[test]
fn candidate_window() {
    let mut s = session();
    type_keys(&mut s, "su3");
    let update = press(&mut s, KeyCode::Down);
    let view = update.candidates.expect("要開候選窗");
    assert!(update.handled && update.suggestion.is_none());
    assert_eq!((view.selected, view.page), (0, 0));
    assert!(view.items.len() == 9 && view.pages > 1);
    assert!(view.items.contains(&"妳".to_string()));

    // ↓ 移動、→ 翻頁、← 翻回來
    assert_eq!(press(&mut s, KeyCode::Down).candidates.map(|v| v.selected), Some(1));
    assert_eq!(press(&mut s, KeyCode::Right).candidates.map(|v| (v.page, v.selected)), Some((1, 0)));
    assert_eq!(press(&mut s, KeyCode::Left).candidates.map(|v| (v.page, v.selected)), Some((0, 0)));
    // 已經在第一頁就不動
    assert_eq!(press(&mut s, KeyCode::Left).candidates.map(|v| v.page), Some(0));

    // 數字選字
    let number = view.items.iter().position(|item| item == "妳").unwrap() + 1;
    let update = s.handle_key(&event(char::from_digit(number as u32, 10).unwrap()));
    assert!(update.candidates.is_none());
    assert_eq!(marked(&update), Some("妳"));

    // Esc 只關候選窗，組字區還在
    press(&mut s, KeyCode::Down);
    let update = press(&mut s, KeyCode::Escape);
    assert!(update.handled && update.candidates.is_none() && !s.composer().is_empty());
    // 候選窗開著時打別的字：關掉候選窗，照常輸入
    press(&mut s, KeyCode::Down);
    let update = s.handle_key(&event('c'));
    assert!(update.candidates.is_none());
    assert_eq!(marked(&update), Some("妳ㄏ"));
}

#[test]
fn tab_accepts_suggestion() {
    let mut s = session();
    let (_, update) = type_keys(&mut s, "inte");
    assert_eq!(update.suggestion.as_deref(), Some("international"));
    let update = press(&mut s, KeyCode::Tab);
    assert_eq!(marked(&update), Some("international"));
    assert!(update.suggestion.is_none());
    // 關掉推薦詞就不顯示
    let mut s = session();
    s.set_options(Options { suggestions: false, shift_toggles_english: true });
    assert!(type_keys(&mut s, "inte").1.suggestion.is_none());
}

#[test]
fn tab_accepts_correction() {
    let mut s = session();
    // 好嗎的三聲按成隔壁的 2
    let (_, update) = type_keys(&mut s, "su3cl2a87");
    assert_eq!(marked(&update), Some("你cl2a87"));
    assert_eq!(update.suggestion.as_deref(), Some("好嗎"));
    let update = press(&mut s, KeyCode::Tab);
    assert!(update.handled);
    assert_eq!(marked(&update), Some("你好嗎"));
    assert_eq!(press(&mut s, KeyCode::Enter).commit, "你好嗎");
    // 修好之後，Tab 照常接受補完
    let (_, update) = type_keys(&mut s, &dachen("ㄖㄣˊ ㄍㄨㄥ"));
    assert_eq!(update.suggestion.as_deref(), Some("人工智慧"));
    // 關掉推薦詞就不提修正
    let mut s = session();
    s.set_options(Options { suggestions: false, shift_toggles_english: true });
    assert!(type_keys(&mut s, "su3cl2").1.suggestion.is_none());
}

#[test]
fn shift_tap_toggles_english_mode() {
    let mut s = session();
    type_keys(&mut s, "su3");
    s.shift_down(1.0);
    let update = s.shift_up(1.1).expect("短按要切換");
    assert_eq!(update.badge, Some("A"));
    assert_eq!(update.commit, "你");
    // 英數模式：全部交還給 app
    assert!(!s.handle_key(&event('s')).handled);
    assert!(!s.test_key(&event('s')));
    s.shift_down(2.0);
    assert_eq!(s.shift_up(2.1).and_then(|u| u.badge), Some("注"));
    assert!(s.handle_key(&event('s')).handled);
    press(&mut s, KeyCode::Escape);

    // 按太久、或中間按了別的鍵（Shift+字母）都不算
    s.shift_down(3.0);
    assert!(s.shift_up(3.6).is_none());
    s.shift_down(4.0);
    s.handle_key(&event('A'));
    assert!(s.shift_up(4.1).is_none());
    press(&mut s, KeyCode::Escape);
    // 關掉這個習慣
    s.set_options(Options { suggestions: true, shift_toggles_english: false });
    s.shift_down(5.0);
    assert!(s.shift_up(5.1).is_none());
}

#[test]
fn english_mode_is_shared_across_sessions() {
    let shared = engine();
    let mut a = Session::new(shared.clone());
    let mut b = Session::new(shared.clone());
    a.shift_down(1.0);
    a.shift_up(1.1);
    assert!(!b.handle_key(&event('s')).handled);
    shared.set_english_only("", false);
    assert!(b.handle_key(&event('s')).handled);
}

#[test]
fn english_mode_is_remembered_per_app() {
    let path = std::env::temp_dir().join(format!("zhuying-test-apps-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let data = engine().data.clone();
    let open = || Arc::new(zhuying_core::Engine::new(data.clone(), UserMemory::new(Some(path.clone()))));
    let shared = open();
    let mut s = Session::new(shared.clone());
    assert!(s.activate("terminal").is_none());
    s.shift_down(1.0);
    assert_eq!(s.shift_up(1.1).and_then(|u| u.badge), Some("A"));
    // 換到別的 app 還是自動判斷，回來又是英數；模式不同才提示
    assert_eq!(s.activate("chat").and_then(|u| u.badge), Some("注"));
    assert!(s.handle_key(&event('s')).handled);
    press(&mut s, KeyCode::Escape);
    assert!(s.activate("notes").is_none());
    assert_eq!(s.activate("terminal").and_then(|u| u.badge), Some("A"));
    assert!(!s.handle_key(&event('s')).handled);
    // 清除學習記錄不影響；重新開機後還記得
    shared.memory().clear();
    let mut again = Session::new(open());
    assert_eq!(again.activate("terminal").and_then(|u| u.badge), Some("A"));
    // 關掉這個習慣就全部回到自動判斷
    shared.reset_english_only();
    assert!(s.handle_key(&event('s')).handled);
    assert!(Session::new(open()).activate("terminal").is_none());
    let _ = std::fs::remove_file(&path);
}

#[test]
fn candidates_by_mouse() {
    let mut s = session();
    assert!(s.pick_candidate(0).is_none() && s.page_candidates(1).is_none());
    type_keys(&mut s, "su3");
    let first = press(&mut s, KeyCode::Down).candidates.expect("要開候選窗");
    let second = s.page_candidates(1).and_then(|u| u.candidates).expect("還開著");
    assert_eq!((second.page, second.selected), (first.page + 1, 0));
    assert_ne!(first.items, second.items);
    // 超過這一頁的不算；點了就換成那個字
    assert!(s.pick_candidate(500).is_none());
    s.page_candidates(-1);
    let update = s.pick_candidate(1).expect("點得到");
    assert_eq!(marked(&update), Some(first.items[1].as_str()));
    assert!(update.candidates.is_none());
}

/// `test_key` 的答案要跟實際處理的結果一致（Windows 會先問再送按鍵）。
#[test]
fn test_key_matches_handle_key() {
    let codes = [
        KeyCode::Enter, KeyCode::Tab, KeyCode::Backspace, KeyCode::Delete, KeyCode::Escape, KeyCode::Left, KeyCode::Right,
        KeyCode::Up, KeyCode::Down, KeyCode::Home, KeyCode::End, KeyCode::PageUp, KeyCode::PageDown, KeyCode::Other,
    ];
    let chars: Vec<char> = "su3cl3 hello 2. inte`,<A1;/-'~\\[=".chars().collect();
    let mut s = session();
    let mut seed = 12345u32;
    let mut next = move |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as usize % n
    };
    for _ in 0..20000 {
        let mut e = if next(4) == 0 { KeyEvent::new(codes[next(codes.len())]) } else { event(chars[next(chars.len())]) };
        e.modifier = next(40) == 0;
        e.keypad = next(40) == 0;
        e.caps_lock = next(60) == 0;
        let expected = s.test_key(&e);
        assert_eq!(s.handle_key(&e).handled, expected, "{e:?}");
    }
}

struct Weather;

impl Predictor for Weather {
    fn predict(&self, before: &str) -> Option<String> {
        before.ends_with("今天").then(|| "天氣".to_string())
    }
}

#[test]
fn predictor_plugin_supplies_continuations() {
    let shared = engine();
    // 沒掛外掛：只有內建的詞庫補完
    let mut s = Session::new(shared.clone());
    assert!(type_keys(&mut s, &dachen("ㄐㄧㄣ ㄊㄧㄢ")).1.suggestion.is_none());
    press(&mut s, KeyCode::Escape);

    shared.set_predictor(Some(Arc::new(Weather)));
    let (_, update) = type_keys(&mut s, &dachen("ㄐㄧㄣ ㄊㄧㄢ"));
    assert_eq!(update.suggestion.as_deref(), Some("天氣"));
    // Tab：送出組字區與預測的續寫
    let update = press(&mut s, KeyCode::Tab);
    assert!(update.handled && update.marked.is_none());
    assert_eq!(update.commit, "今天天氣");

    // 送出後也看得到前文：組字區是空的也能預測、能用 Tab 接受
    type_keys(&mut s, &dachen("ㄐㄧㄣ ㄊㄧㄢ"));
    assert_eq!(press(&mut s, KeyCode::Enter).suggestion.as_deref(), Some("天氣"));
    assert!(s.test_key(&KeyEvent::new(KeyCode::Tab)));
    assert_eq!(press(&mut s, KeyCode::Tab).commit, "天氣");
    // 內建補完有推薦時以它為準
    assert_eq!(type_keys(&mut s, "inte").1.suggestion.as_deref(), Some("international"));
    press(&mut s, KeyCode::Escape);
    // 換了輸入對象，前文就不算數
    type_keys(&mut s, &dachen("ㄐㄧㄣ ㄊㄧㄢ"));
    press(&mut s, KeyCode::Enter);
    s.activate("");
    assert!(!s.test_key(&KeyEvent::new(KeyCode::Tab)));
    assert!(press(&mut s, KeyCode::Other).suggestion.is_none());

    shared.set_predictor(None);
    assert!(type_keys(&mut s, &dachen("ㄐㄧㄣ ㄊㄧㄢ")).1.suggestion.is_none());
}

#[test]
fn memory_is_shared_between_processes() {
    // 兩份學習記錄指向同一個檔案，像 Windows 上兩個 app 各載入一份輸入法
    let path = std::env::temp_dir().join(format!("zhuying-test-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let data = engine().data.clone();
    let open = || Arc::new(zhuying_core::Engine::new(data.clone(), UserMemory::new(Some(path.clone()))));
    let (a, b) = (open(), open());

    let mut first = Session::new(a.clone());
    type_keys(&mut first, "2. ");
    press(&mut first, KeyCode::Down);
    first.handle_key(&event('8'));
    assert_eq!(press(&mut first, KeyCode::Enter).commit, "2. ");

    // 另一個程序取得焦點時讀到新的記錄
    let mut second = Session::new(b.clone());
    assert_eq!(marked(&type_keys(&mut second, "2. ").1), Some("都"));
    press(&mut second, KeyCode::Escape);
    second.activate("");
    assert_eq!(marked(&type_keys(&mut second, "2. ").1), Some("2. "));

    // 清除學習記錄也會寫進檔案
    a.memory().clear();
    assert_eq!(marked(&type_keys(&mut Session::new(open()), "2. ").1), Some("都"));
    let _ = std::fs::remove_file(&path);
}
