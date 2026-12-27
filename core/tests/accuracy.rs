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
    let words = top_words(&english, 5000);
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

fn top_words(lines: &str, count: usize) -> Vec<&str> {
    lines.lines().filter(|l| !l.starts_with('#')).take(count).filter_map(|l| l.split(' ').next()).collect()
}

/// 常用多音節詞（每個讀音取最高分的詞）：文字、讀音、分數。
fn common_phrases(lexicon: &str, count: usize) -> Vec<(&str, &str, f64)> {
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
    phrases.truncate(count);
    phrases
}

#[test]
fn chinese_phrases() {
    let lexicon = source("lexicon.txt");
    let phrases = common_phrases(&lexicon, 3000);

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
fn chinese_right_after_english() {
    // 英文字不打空白直接接中文；全小寫、首字母大寫、全大寫都要分得出來
    let (lexicon, english) = (source("lexicon.txt"), source("english.txt"));
    let phrases = common_phrases(&lexicon, 1500);
    let words: Vec<&str> = top_words(&english, 1500).into_iter().filter(|w| w.len() > 1 && w.chars().all(|c| c.is_ascii_lowercase())).collect();
    let capitalized = |w: &str| w[..1].to_uppercase() + &w[1..];
    for style in [str::to_string, capitalized, str::to_uppercase] {
        let mut wrong = vec![];
        for (i, word) in words.iter().enumerate() {
            let (text, reading, _) = phrases[i * 7 % phrases.len()];
            let word = style(word);
            let t = typist(None).typed(&(word.clone() + &dachen(reading)));
            let shown = t.committed.clone() + &t.display();
            if !shown.strip_prefix(&word).is_some_and(|rest| rest.chars().count() == text.chars().count() && !rest.is_ascii()) {
                wrong.push(format!("{word}{text}→{shown}"));
            }
        }
        let rate = 1.0 - wrong.len() as f64 / words.len() as f64;
        println!("英文接中文（{}）：{:.2}%，錯的：{:?}", style("word"), rate * 100.0, &wrong[..wrong.len().min(20)]);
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

/// 把第 `at` 個鍵換成同一排左邊或右邊的鍵。
fn mistype(keys: &str, at: usize, right: bool) -> Option<String> {
    let mut chars: Vec<char> = keys.chars().collect();
    let row: Vec<char> = ["1234567890-", "qwertyuiop", "asdfghjkl;", "zxcvbnm,./"].iter().find(|r| r.contains(chars[at]))?.chars().collect();
    let index = row.iter().position(|&c| c == chars[at])?;
    chars[at] = *row.get(if right { index + 1 } else { index.checked_sub(1)? })?;
    Some(chars.into_iter().collect())
}

#[test]
fn corrects_typos() {
    // 常用詞夾在句子裡（我…嗎），其中一鍵按到隔壁，或相鄰兩鍵按反
    let lexicon = source("lexicon.txt");
    let (mut fixed, mut wrong, mut missed) = (0, vec![], vec![]);
    for (n, &(_, reading, _)) in common_phrases(&lexicon, 1000).iter().enumerate() {
        let keys = dachen(reading);
        let at = n * 7 % (keys.len() - 1);
        let typo = if n % 3 == 0 {
            let mut chars: Vec<char> = keys.chars().collect();
            chars.swap(at, at + 1);
            Some(chars.into_iter().collect())
        } else {
            mistype(&keys, at, n % 2 == 0)
        };
        let Some(typo) = typo.filter(|typo| *typo != keys) else { continue };
        let want = Typist::new().typed(&format!("ji3{keys}a87")).display();
        let mut t = Typist::new().typed(&format!("ji3{typo}a87"));
        // 打錯的鍵剛好也拼得出別的字、或英文已經送出的，本來就看不出來
        if !t.committed.is_empty() || t.composer.segments().iter().all(|s| s.language == Some(Language::Zh)) {
            continue;
        }
        let shown = t.display();
        if !t.composer.accept_correction() {
            missed.push(format!("{typo}：{shown}"));
        } else if t.display() == want {
            fixed += 1;
        } else {
            wrong.push(format!("{typo}：{shown}→{}（要 {want}）", t.display()));
        }
    }
    let total = (fixed + wrong.len() + missed.len()) as f64;
    println!("打錯一鍵 {total} 次：修對 {:.1}%，修錯 {:?}，沒提 {:?}", fixed as f64 / total * 100.0, wrong, &missed[..missed.len().min(40)]);
    assert!(total > 300.0 && fixed as f64 / total > 0.85);
    assert!((wrong.len() as f64) / total < 0.03);
}

#[test]
fn no_corrections_for_correct_typing() {
    // 照常打字時，每按一鍵都不該跳出修正
    let (lexicon, english) = (source("lexicon.txt"), source("english.txt"));
    let mut texts: Vec<String> = common_phrases(&lexicon, 1000).iter().map(|p| dachen(p.1)).collect();
    texts.extend(top_words(&english, 2000).iter().map(|w| format!("{w} ")));
    // 英文字、數字夾在中文裡
    texts.extend(top_words(&english, 300).iter().filter(|w| w.len() > 1).map(|w| format!("ji3m/4{w}2k7")));
    for n in ["1", "3", "5", "10", "2026"] {
        texts.extend(common_phrases(&lexicon, 150).iter().map(|p| format!("ji3u.3{n}{}", dachen(p.1))));
    }
    let mut alarms = vec![];
    for text in &texts {
        let mut t = Typist::new();
        for (i, c) in text.char_indices() {
            t.type_keys(&text[i..i + c.len_utf8()]);
            if let Some(correction) = t.composer.correction() {
                alarms.push(format!("{}：{}→{}", &text[..i + c.len_utf8()], t.display(), correction.text));
            }
        }
    }
    assert!(alarms.is_empty(), "{alarms:?}");
}
