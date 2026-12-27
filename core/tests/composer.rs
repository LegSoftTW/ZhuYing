mod support;

use std::sync::Arc;

use support::{dachen, engine, Typist};
use zhuying_core::{Engine, Language, UserMemory, MAX_KEYS};

fn typed(text: &str) -> Typist {
    Typist::new().typed(text)
}

fn candidate_texts(t: &Typist) -> Vec<String> {
    t.composer.candidates().into_iter().map(|c| c.text).collect()
}

fn suggestion(t: &Typist) -> Option<String> {
    t.composer.suggestion().map(|s| s.text)
}

fn correction(t: &Typist) -> Option<String> {
    t.composer.correction().map(|c| c.text)
}

#[test]
fn chinese() {
    assert_eq!(typed("su3cl3").display(), "你好");
    assert_eq!(typed(&dachen("ㄐㄧㄣ ㄊㄧㄢ ㄊㄧㄢ ㄑㄧˋ ㄏㄣˇ ㄏㄠˇ")).display(), "今天天氣很好");
}

#[test]
fn english_commits_on_space() {
    let t = typed("hello ");
    assert_eq!(t.committed, "hello ");
    assert!(t.composer.is_empty());
    assert_eq!(typed("this is a simple test ").committed, "this is a simple test ");
}

#[test]
fn numbers() {
    assert_eq!(typed("2026").display(), "2026");
}

#[test]
fn shift_locks_english() {
    assert_eq!(typed("Hello").display(), "Hello");
    assert_eq!(typed("Hello ").committed, "Hello ");
    // 按過 Shift 的字整個是英文，即使後半能拼成注音
    assert_eq!(typed("Su3").display(), "Su3");
    assert_eq!(typed("iPhone ").committed, "iPhone ");
}

#[test]
fn chinese_right_after_english() {
    for (keys, text) in [("hello", "hello"), ("Claude", "Claude"), ("iPhone", "iPhone"), ("LINE", "LINE"), ("ChatGPT", "ChatGPT")] {
        assert_eq!(typed(&(keys.to_string() + &dachen("ㄋㄧˇ ㄏㄠˇ"))).display(), format!("{text}你好"));
        assert_eq!(typed(&(keys.to_string() + &dachen("ㄧㄠˋ"))).display(), format!("{text}要"));
    }
    // 兩個英文字之間一定有空白，不會把 up 當成黏在後面的另一個字
    assert_eq!(typed("forup ").display(), "for因");
    // 大寫的字後面接數字、空白還是英文
    assert_eq!(typed("Room204").display(), "Room204");
    assert_eq!(typed("Backup ").enter(), "Backup ");
}

#[test]
fn misjudged_words_in_memory_do_not_stick() {
    // 以前判斷錯而記成英文字的（createxu、slackwj），與單獨的聲調鍵，不能讓後面的中文出不來
    let path = std::env::temp_dir().join(format!("zhuying-test-{}.json", std::process::id()));
    std::fs::write(&path, r#"{"languages":{" ":"en","3":"en"},"words":{"createxu":1,"slackwj":1,"finmind":5}}"#).unwrap();
    let engine = Arc::new(Engine::new(engine().data.clone(), UserMemory::new(Some(path.clone()))));
    std::fs::remove_file(&path).unwrap();
    let typed = |keys: &str| Typist::with(None, engine.clone()).typed(keys).display();
    assert_eq!(typed("createxu3"), "create理");
    assert_eq!(typed("slackwj/ "), "slack通");
    assert_eq!(typed("finmindji3"), "finmind我");
}

#[test]
fn candidates_reach_further_back() {
    // 顯示成 xa87：87 是啊，再往前一個鍵 a87 是嗎，兩種都能選
    let mut t = typed("xa87");
    assert_eq!(t.display(), "xa87");
    let list = candidate_texts(&t);
    assert_eq!(list[0], "嗎");
    assert!(list[..9].contains(&"啊".to_string()), "{list:?}");
    t.pick("嗎");
    assert_eq!(t.display(), "x嗎");
    // 按過 Shift 的字也可以
    let mut s = typed("Su3");
    s.pick("以");
    assert_eq!(s.display(), "S以");
    // 已經是中文、但多抓了一個鍵
    let mut l = typed("levelsu3");
    assert_eq!(l.display(), "level你");
    assert_eq!(candidate_texts(&l)[0], "你");
    assert!(candidate_texts(&l)[..9].contains(&"以".to_string()));
    l.pick("以");
    assert_eq!(l.display(), "levels以");
    // 數字的尾巴是注音
    let mut n = typed("must5187");
    n.pick("吧");
    assert_eq!(n.display(), "must5吧");
    // 一般中文的候選不受影響
    assert!(!candidate_texts(&typed("su3")).contains(&"以".to_string()));
}

#[test]
fn ambiguous_follows_context() {
    let zh = Typist::context(Language::Zh).typed("up ");
    assert_eq!(zh.display(), "因");
    assert!(zh.committed.is_empty());
    // 英文前文時顯示 up，但有歧義所以先留在組字區，下一個明確的英文字一起送出
    let mut en = Typist::context(Language::En).typed("up ");
    assert_eq!(en.display(), "up ");
    en.type_keys("and ");
    assert_eq!(en.committed, "up and ");
}

#[test]
fn mixed_sentence() {
    let mut t = typed(&(dachen("ㄨㄛˇ ㄐㄧㄣ ㄊㄧㄢ ㄧㄠˋ") + "meeting"));
    assert_eq!(t.display(), "我今天要meeting");
    t.type_keys(" ");
    assert_eq!(t.committed, "我今天要meeting ");
}

#[test]
fn english_then_chinese() {
    assert_eq!(typed(&("ok ".to_string() + &dachen("ㄨㄛˇ ㄓ ㄉㄠˋ ㄌㄜ˙"))).enter(), "ok 我知道了");
}

#[test]
fn shifted_punctuation_follows_context() {
    assert_eq!(typed("su3cl3<").display(), "你好，");
    assert_eq!(typed("hello<").display(), "hello<");
    assert_eq!(typed(&(dachen("ㄏㄠˇ ㄇㄚ˙") + "?")).display(), "好嗎？");
}

#[test]
fn punctuation_after_english() {
    assert_eq!(typed("hello, world ").committed, "hello, world ");
}

#[test]
fn pending_bopomofo() {
    assert_eq!(typed("su").display(), "ㄋㄧ");
    // Enter 時沒打完的注音以原按鍵送出
    assert_eq!(typed("su").enter(), "su");
}

#[test]
fn backspace() {
    let mut t = typed("su3cl3");
    t.composer.backspace();
    assert_eq!(t.display(), "你ㄏㄠ");
    t.composer.backspace();
    t.composer.backspace();
    assert_eq!(t.display(), "你");
}

#[test]
fn candidates() {
    let mut t = typed("su3");
    assert!(candidate_texts(&t).contains(&"妳".to_string()));
    t.pick("妳");
    assert_eq!(t.display(), "妳");
    // 判斷成中文時，第一個候選是英文解讀
    let z = Typist::context(Language::Zh).typed("up ");
    assert_eq!(candidate_texts(&z)[0], "up ");
}

#[test]
fn literal_candidates() {
    let shared = engine();
    let mut t = Typist::with(None, shared.clone()).typed("2. ");
    assert_eq!(t.display(), "都");
    // 第一頁最後兩格：原樣按鍵與注音
    let list = t.composer.candidates();
    assert_eq!(list[7].text, "2. ");
    assert_eq!(list[8].text, "ㄉㄡ");
    t.composer.select(&list[7]);
    assert_eq!(t.enter(), "2. ");
    // 選過一次，下次同樣的按鍵就是原樣
    assert_eq!(Typist::with(None, shared).typed("2. ").display(), "2. ");

    let mut b = typed("2. ");
    let bopomofo = b.composer.candidates()[8].clone();
    b.composer.select(&bopomofo);
    assert_eq!(b.enter(), "ㄉㄡ");
    // 詞也能選回注音
    assert!(candidate_texts(&typed(&dachen("ㄋㄧˇ ㄏㄠˇ"))).contains(&"ㄋㄧˇㄏㄠˇ".to_string()));
}

#[test]
fn settings() {
    // 關掉推薦就沒有補完，Tab 也不會改動組字區
    let mut t = typed("inte");
    assert!(t.composer.suggestion().is_some());
    t.composer.suggests_completions = false;
    assert!(t.composer.suggestion().is_none());
    t.composer.accept_suggestion();
    assert_eq!(t.display(), "inte");
    // 清除學習記錄後回到預設判斷
    let shared = engine();
    let mut a = Typist::with(None, shared.clone()).typed("2. ");
    let literal = a.composer.candidates()[7].clone();
    a.composer.select(&literal);
    assert_eq!(Typist::with(None, shared.clone()).typed("2. ").display(), "2. ");
    shared.memory().clear();
    assert_eq!(Typist::with(None, shared).typed("2. ").display(), "都");
}

#[test]
fn cursor_advances_after_selection() {
    let mut t = typed(&dachen("ㄋㄧˇ ㄏㄠˇ ㄇㄚ˙"));
    t.composer.move_to_start();
    t.composer.move_right();
    assert_eq!(t.cursor(), 1);
    t.pick("妳");
    assert_eq!(t.display(), "妳好嗎");
    assert_eq!(t.cursor(), 2);
    // 接著按 ↓ 就是下一個字的候選
    assert!(candidate_texts(&t).contains(&"郝".to_string()));
    // 已經在最後就留在最後
    let mut e = typed("su3");
    e.pick("妳");
    assert_eq!(e.cursor(), 1);
}

#[test]
fn cursor_movement() {
    let mut t = typed("su3cl3");
    t.composer.move_left();
    assert_eq!(t.cursor(), 1);
    t.composer.move_to_start();
    assert_eq!(t.cursor(), 0);
}

#[test]
fn long_buffer_auto_commits() {
    let t = typed(&"su3".repeat(30));
    assert!(!t.committed.is_empty());
    assert!(t.composer.keys().len() <= MAX_KEYS);
}

#[test]
fn backtick_full_width_symbols() {
    assert_eq!(typed("su3cl3`,").display(), "你好，");
    // 英文前文也一律全形
    assert_eq!(Typist::context(Language::En).typed("hello`.").display(), "hello。");
    assert_eq!(typed("`[su3cl3`]").display(), "「你好」");
    assert_eq!(typed("su3`?").display(), "你？");
    // 後面不是符號鍵時，` 照原樣輸出
    assert_eq!(typed("`ls ").enter(), "`ls ");
    let mut t = typed("`,");
    assert!(t.composer.is_symbol_only());
    assert_eq!(t.enter(), "，");
}

#[test]
fn symbol_candidates() {
    // Shift＋. 可以換成半形或相近的符號
    let shared = engine();
    let mut t = Typist::with(Some(Language::Zh), shared.clone()).typed(">");
    assert_eq!(t.display(), "。");
    assert!(t.composer.is_symbol_only());
    let list = candidate_texts(&t);
    assert_eq!(list[0], "。");
    assert!(list.contains(&"》".to_string()));
    t.pick(">");
    assert_eq!(t.enter(), ">");
    // 選符號不影響前文判斷，也不會被記成英文
    assert_eq!(t.composer.context, Some(Language::Zh));
    assert_eq!(Typist::with(Some(Language::Zh), shared).typed(">").display(), "。");

    // 英文前文是半形，第二個是全形
    assert_eq!(candidate_texts(&Typist::context(Language::En).typed(">"))[..2], [">", "。"]);

    // 組字區中間的符號、` 打出的全形符號、不帶 Shift 的標點也一樣
    assert!(candidate_texts(&typed("su3cl3<")).contains(&"<".to_string()));
    let backtick = candidate_texts(&typed("`."));
    assert_eq!(backtick[0], "。");
    assert!(backtick.contains(&".".to_string()));
    assert!(candidate_texts(&typed("hello.")).contains(&"…".to_string()));
    let mut comma = typed("hello,");
    comma.pick("，");
    assert_eq!(comma.enter(), "hello，");
}

#[test]
fn number_candidates() {
    let list = candidate_texts(&typed("2026"));
    for text in ["2026", "２０２６", "二〇二六"] {
        assert!(list.contains(&text.to_string()), "{list:?}");
    }
}

#[test]
fn english_suggestion() {
    let mut t = typed("inte");
    assert_eq!(suggestion(&t).as_deref(), Some("rnational"));
    t.composer.accept_suggestion();
    assert_eq!(t.display(), "international");
    assert!(t.composer.suggestion().is_none());
    t.type_keys(" ");
    assert_eq!(t.committed, "international ");
    // 大寫照著補
    assert_eq!(suggestion(&typed("INTE")).as_deref(), Some("RNATIONAL"));
    // 已經是更常用的字、字母太少、游標不在最後都不推薦
    assert!(suggestion(&typed("the")).is_none());
    assert!(suggestion(&typed("in")).is_none());
    let mut m = typed("su3inte");
    m.composer.move_left();
    assert!(m.composer.suggestion().is_none());
}

#[test]
fn chinese_suggestion() {
    let mut t = typed(&dachen("ㄖㄣˊ ㄍㄨㄥ"));
    assert_eq!(t.display(), "人工");
    assert_eq!(suggestion(&t).as_deref(), Some("智慧"));
    t.composer.accept_suggestion();
    assert_eq!(t.display(), "人工智慧");
    assert_eq!(t.enter(), "人工智慧");
    // 前面還有別的字也能補
    let mut s = typed(&dachen("ㄨㄛˇ ㄉㄜ˙ ㄒㄧㄣˋ ㄩㄥˋ"));
    assert_eq!(suggestion(&s).as_deref(), Some("卡"));
    s.composer.accept_suggestion();
    assert_eq!(s.enter(), "我的信用卡");
    // 只多一個虛詞、或補完後少見很多的不推薦
    assert!(suggestion(&typed(&dachen("ㄐㄧㄣ ㄊㄧㄢ"))).is_none());
    // 注音還沒打完時不推薦
    assert!(suggestion(&typed(&(dachen("ㄖㄣˊ ㄍㄨㄥ") + "5"))).is_none());
}

#[test]
fn corrects_a_neighboring_key() {
    // 好的三聲（3）按成隔壁的 2：一打錯就提，繼續打下去也還在
    let mut t = typed("su3cl2");
    assert_eq!(t.display(), "你cl2");
    assert_eq!(correction(&t).as_deref(), Some("你好"));
    t.type_keys("a87");
    assert_eq!(correction(&t).as_deref(), Some("好嗎"));
    assert!(t.composer.accept_correction());
    assert_eq!(t.display(), "你好嗎");
    assert!(t.composer.correction().is_none() && !t.composer.accept_correction());
    assert_eq!(t.enter(), "你好嗎");
    // 錯在句子中間，只顯示改到的那一段
    let middle = typed(&(dachen("ㄨㄛˇ ㄐㄧㄣ ㄊㄧㄢ") + "cl2" + &dachen("ㄒㄧㄤˇ ㄑㄩˋ")));
    assert_eq!(correction(&middle).as_deref(), Some("好"));
}

#[test]
fn corrects_swapped_keys() {
    let mut t = typed("su3lc3");
    assert_eq!(correction(&t).as_deref(), Some("你好"));
    t.composer.accept_correction();
    assert_eq!(t.display(), "你好");
}

#[test]
fn corrects_misspelled_english() {
    let mut t = typed("helko");
    assert_eq!(correction(&t).as_deref(), Some("hello"));
    t.composer.accept_correction();
    t.type_keys(" ");
    assert_eq!(t.committed, "hello ");
    // 還在打的字（是某個常用字的開頭）先推薦補完，不當成打錯
    assert!(correction(&typed("inte")).is_none());
    assert!(correction(&typed("hadn'")).is_none());
}

#[test]
fn leaves_deliberate_text_alone() {
    // 正常的中英數混打
    for keys in ["su3cl3", "gpt4", "h264", "iphone15", "mp3", "2026", &(dachen("ㄨㄛˇ ㄧㄡˇ") + "3" + &dachen("ㄍㄜ˙")), &(dachen("ㄨㄛˇ ㄩㄥˋ") + "line" + &dachen("ㄉㄜ˙"))] {
        assert_eq!(correction(&typed(keys)), None, "{keys}");
    }
    // 單一個字太容易碰巧湊出來，要緊鄰其他中文才提
    assert!(correction(&typed("cl2")).is_none());
    // 按著 Shift 打的不動
    assert!(correction(&typed("su3CL2")).is_none());
    // 從候選窗選定原樣輸出的不動
    let mut t = typed("su3cl2");
    t.composer.move_left();
    t.pick("cl");
    t.composer.move_to_end();
    assert!(t.composer.correction().is_none());
    // 游標不在最後、關掉推薦詞時不提
    let mut m = typed("su3cl2");
    m.composer.move_left();
    assert!(m.composer.correction().is_none());
    let mut off = typed("su3cl2");
    off.composer.suggests_completions = false;
    assert!(off.composer.correction().is_none());
}

#[test]
fn learned_language_spares_longer_syllables() {
    // 選過「87」是啊，不是數字
    let engine = engine();
    let mut t = Typist::with(None, engine.clone());
    t.type_keys("87");
    assert_eq!(t.display(), "87");
    t.pick("啊");
    assert_eq!(t.enter(), "啊");
    let typed = |keys: &str| Typist::with(None, engine.clone()).typed(keys).display();
    assert_eq!(typed("87"), "啊");
    assert_eq!(typed("su387"), "你啊");
    // 嗎、吧、啦的結尾也是 87，不能被拆成「a啊」
    assert_eq!(typed("cl3a87"), "好嗎");
    assert_eq!(typed("187"), "吧");
    assert_eq!(typed("x87"), "啦");
}
