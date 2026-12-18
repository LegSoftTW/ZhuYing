//! 大量常用英文字與中文詞的判斷正確率。

mod support;

use std::collections::HashSet;

use support::{dachen, source, Typist};
use zhuying_core::Language;

const CONTEXTS: [Option<Language>; 3] = [None, Some(Language::En), Some(Language::Zh)];

fn typist(context: Option<Language>) -> Typist {
    Typist::with(context, support::engine())
}

#[test]
fn english_words() {
    let english = source("english.txt");
    let words: Vec<&str> = english.lines().filter(|l| !l.starts_with('#')).take(5000).filter_map(|l| l.split(' ').next()).collect();
    for context in CONTEXTS {
        let mut wrong = vec![];
        for word in &words {
            let typed = format!("{word} ");
            if typist(context).typed(&typed).enter() != typed {
                wrong.push(*word);
            }
        }
        let rate = 1.0 - wrong.len() as f64 / words.len() as f64;
        println!("English（前文 {context:?}）：{:.2}%，錯的：{:?}", rate * 100.0, &wrong[..wrong.len().min(40)]);
        assert!(rate > if context == Some(Language::Zh) { 0.97 } else { 0.99 });
    }
}

#[test]
fn chinese_phrases() {
    // 常用多音節詞（每個讀音取最高分的詞）
    let lexicon = source("lexicon.txt");
    let mut seen = HashSet::new();
    let mut phrases: Vec<(&str, &str, f64)> = lexicon
        .lines()
        .filter_map(|line| {
            let mut parts = line.split(' ');
            let (reading, text, score) = (parts.next()?, parts.next()?, parts.next()?.parse().ok()?);
            (reading.contains('-') && seen.insert(reading)).then_some((text, reading, score))
        })
        .collect();
    phrases.sort_by(|a, b| b.2.total_cmp(&a.2));
    phrases.truncate(3000);

    for context in CONTEXTS {
        let mut not_chinese = vec![];
        let mut exact = 0;
        for &(text, reading, _) in &phrases {
            let t = typist(context).typed(&dachen(reading));
            if t.composer.segments().iter().all(|s| s.language == Some(Language::Zh)) && t.committed.is_empty() {
                exact += (t.display() == text) as usize;
            } else {
                not_chinese.push(format!("{text}→{}{}", t.committed, t.display()));
            }
        }
        let count = phrases.len() as f64;
        let rate = 1.0 - not_chinese.len() as f64 / count;
        println!("Chinese（前文 {context:?}）：判成中文 {:.2}%，完全相同 {:.2}%，錯的：{:?}", rate * 100.0, exact as f64 / count * 100.0, &not_chinese[..not_chinese.len().min(40)]);
        assert!(rate > 0.99);
    }
}

#[test]
fn english_sentences() {
    let sentences = [
        "i think we should go to the meeting tomorrow ",
        "can you send me the file before lunch ",
        "this is not what i expected at all ",
        "let me know if you have any questions ",
        "the quick brown fox jumps over the lazy dog ",
        "we need to fix this bug as soon as possible ",
        "so do you want to grab a coffee later ",
        "she said it was ok but i am not sure ",
    ];
    for sentence in sentences {
        assert_eq!(Typist::new().typed(sentence).committed, sentence);
    }
}

#[test]
fn chinese_sentences() {
    let sentences = [
        ("我今天要去開會", "ㄨㄛˇ ㄐㄧㄣ ㄊㄧㄢ ㄧㄠˋ ㄑㄩˋ ㄎㄞ ㄏㄨㄟˋ"),
        ("這個問題很重要", "ㄓㄜˋ ㄍㄜ˙ ㄨㄣˋ ㄊㄧˊ ㄏㄣˇ ㄓㄨㄥˋ ㄧㄠˋ"),
        ("我們明天見面", "ㄨㄛˇ ㄇㄣ˙ ㄇㄧㄥˊ ㄊㄧㄢ ㄐㄧㄢˋ ㄇㄧㄢˋ"),
        ("謝謝你的幫忙", "ㄒㄧㄝˋ ㄒㄧㄝ˙ ㄋㄧˇ ㄉㄜ˙ ㄅㄤ ㄇㄤˊ"),
    ];
    for (text, reading) in sentences {
        assert_eq!(Typist::new().typed(&dachen(reading)).display(), text);
    }
}
