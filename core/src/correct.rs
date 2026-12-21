//! 智慧修正：組字區裡有湊不成字詞的按鍵時，列出「只打錯一鍵」的各種可能。

use std::ops::Range;

use crate::model::Key;

/// 鍵盤上的四排鍵，與每排往右錯開的距離（四分之一個鍵寬為單位）。
const ROWS: [(&str, usize); 4] = [("1234567890-", 0), ("qwertyuiop", 2), ("asdfghjkl;", 3), ("zxcvbnm,./", 5)];

fn position(c: char) -> Option<(usize, usize)> {
    ROWS.iter().enumerate().find_map(|(row, (keys, offset))| keys.find(c).map(|i| (row, i * 4 + offset)))
}

/// 鍵盤上緊鄰 `c` 的鍵：同一排的左右，與上下排錯開不到一個鍵寬的。
fn neighbors(c: char) -> impl Iterator<Item = char> {
    let origin = position(c);
    ROWS.iter().enumerate().flat_map(move |(row, (keys, offset))| {
        keys.chars().enumerate().filter_map(move |(i, key)| {
            let (own_row, x) = origin?;
            let distance = (i * 4 + offset).abs_diff(x);
            let adjacent = if row == own_row { distance == 4 } else { row.abs_diff(own_row) == 1 && distance < 4 };
            adjacent.then_some(key)
        })
    })
}

/// `window` 範圍內只改一處的打法：某一鍵換成鄰鍵，或相鄰兩鍵對調。
/// 回傳改過的整串按鍵與動到的位置；按著 Shift 打的鍵是刻意的，不動。
pub(crate) fn variants(keys: &[Key], window: Range<usize>) -> Vec<(Vec<Key>, Range<usize>)> {
    let mut out = vec![];
    for i in window.clone() {
        let key = keys[i];
        if key.shifted {
            continue;
        }
        for neighbor in neighbors(key.ch) {
            let mut changed = keys.to_vec();
            changed[i] = Key::new(neighbor);
            out.push((changed, i..i + 1));
        }
        if i + 1 < window.end && !keys[i + 1].shifted && keys[i + 1] != key {
            let mut changed = keys.to_vec();
            changed.swap(i, i + 1);
            out.push((changed, i..i + 2));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn around(c: char) -> String {
        let mut keys: Vec<char> = neighbors(c).collect();
        keys.sort_unstable();
        keys.into_iter().collect()
    }

    #[test]
    fn neighbors_follow_the_keyboard() {
        assert_eq!(around('2'), "13qw");
        assert_eq!(around('q'), "12aw");
        assert_eq!(around('s'), "adewxz");
        assert_eq!(around('/'), ".;");
        assert_eq!(around(' '), "");
    }

    #[test]
    fn variants_change_one_place() {
        let keys: Vec<Key> = "cl2".chars().map(Key::new).collect();
        let all: Vec<String> = variants(&keys, 1..3).into_iter().map(|(k, _)| k.iter().map(|k| k.ch).collect()).collect();
        assert!(all.contains(&"cl3".to_string()) && all.contains(&"c2l".to_string()));
        assert!(all.iter().all(|v| v.starts_with('c')));
    }
}
