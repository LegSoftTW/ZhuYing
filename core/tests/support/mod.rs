#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use zhuying_core::{compile, Composer, Data, Engine, Key, Language, UserMemory};

pub fn source(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data").join(name);
    std::fs::read_to_string(path).expect("讀不到詞庫")
}

fn data() -> Arc<Data> {
    static DATA: OnceLock<Arc<Data>> = OnceLock::new();
    DATA.get_or_init(|| {
        let bytes = compile::compile(&source("lexicon.txt"), &source("bigrams.txt"), &source("english.txt")).expect("詞庫編譯失敗");
        Arc::new(Data::from_vec(bytes).expect("詞庫格式不符"))
    })
    .clone()
}

/// 每次都用全新的使用者記憶，測試之間互不影響。
pub fn engine() -> Arc<Engine> {
    Arc::new(Engine::new(data(), UserMemory::new(None)))
}

pub fn keys(text: &str) -> Vec<Key> {
    text.chars().map(|c| Key { ch: c, shifted: c.is_uppercase() || "<>?:\"{}|~!@#$%^&*()_+".contains(c) }).collect()
}

const DACHEN: &str = "1ㄅqㄆaㄇzㄈ2ㄉwㄊsㄋxㄌeㄍdㄎcㄏrㄐfㄑvㄒ5ㄓtㄔgㄕbㄖyㄗhㄘnㄙuㄧjㄨmㄩ8ㄚiㄛkㄜ,ㄝ9ㄞoㄟlㄠ.ㄡ0ㄢpㄣ;ㄤ/ㄥ-ㄦ6ˊ3ˇ4ˋ7˙";

/// 大千鍵位反查：注音 → 按鍵。讀音音節以空白或 - 分隔，一聲不標。
pub fn dachen(reading: &str) -> String {
    let table: Vec<char> = DACHEN.chars().collect();
    let key = |symbol: char| table.chunks(2).find(|pair| pair[1] == symbol).map(|pair| pair[0]).expect("不是注音符號");
    reading
        .split([' ', '-'])
        .map(|syllable| {
            let mut out: String = syllable.chars().map(key).collect();
            if !syllable.ends_with(['ˊ', 'ˇ', 'ˋ', '˙']) {
                out.push(' ');
            }
            out
        })
        .collect()
}

/// 模擬輸入法外殼：逐鍵輸入，遇到該送出的時機就送出。
pub struct Typist {
    pub composer: Composer,
    pub committed: String,
}

impl Typist {
    pub fn new() -> Typist {
        Typist::with(None, engine())
    }

    pub fn context(context: Language) -> Typist {
        Typist::with(Some(context), engine())
    }

    pub fn with(context: Option<Language>, engine: Arc<Engine>) -> Typist {
        let mut composer = Composer::new(engine);
        composer.context = context;
        Typist { composer, committed: String::new() }
    }

    pub fn typed(mut self, text: &str) -> Typist {
        self.type_keys(text);
        self
    }

    pub fn type_keys(&mut self, text: &str) {
        for key in keys(text) {
            self.composer.insert(key);
            if key.ch == ' ' && self.composer.should_commit_after_space() {
                self.committed += &self.composer.commit_all();
            }
            self.committed += &self.composer.commit_overflow();
        }
    }

    pub fn display(&self) -> String {
        self.composer.display().0
    }

    pub fn cursor(&self) -> usize {
        self.composer.display().1
    }

    /// 選候選窗裡文字是 `text` 的那一個。
    pub fn pick(&mut self, text: &str) {
        let candidate = self.composer.candidates().into_iter().find(|c| c.text == text).expect("沒有這個候選字");
        self.composer.select(&candidate);
    }

    /// 已送出＋按 Enter 送出剩下的。
    pub fn enter(&mut self) -> String {
        self.committed.clone() + &self.composer.commit_all()
    }
}
