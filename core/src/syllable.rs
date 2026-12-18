//! 注音音節的 16 位元編碼，與大千標準鍵盤配置。

use crate::model::Key;

/// 一個音節：聲母 5 位元、介音 2 位元、韻母 4 位元、聲調 3 位元（0 為一聲）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Syl(pub u16);

const TONES: [char; 4] = ['ˊ', 'ˇ', 'ˋ', '˙'];
const TONE_KEYS: [char; 5] = [' ', '6', '3', '4', '7'];

/// 注音符號所在的位置（0 聲母、1 介音、2 韻母）與編號（從 1 起算）。
fn slot(symbol: char) -> Option<(u16, u16)> {
    match symbol as u32 {
        c @ 0x3105..=0x3119 => Some((0, (c - 0x3105 + 1) as u16)),
        c @ 0x311A..=0x3126 => Some((2, (c - 0x311A + 1) as u16)),
        c @ 0x3127..=0x3129 => Some((1, (c - 0x3127 + 1) as u16)),
        _ => None,
    }
}

impl Syl {
    const SHIFTS: [u16; 3] = [9, 7, 3];
    const MASKS: [u16; 3] = [0x1F, 0x3, 0xF];
    const BASES: [u32; 3] = [0x3105, 0x3127, 0x311A];

    fn part(self, slot: usize) -> u16 {
        (self.0 >> Self::SHIFTS[slot]) & Self::MASKS[slot]
    }

    pub fn tone(self) -> u16 {
        self.0 & 7
    }

    pub fn with_tone(self, tone: u16) -> Syl {
        Syl((self.0 & !7) | tone)
    }

    /// 接上一個注音符號；順序必須是聲母→介音→韻母。
    pub fn push(self, symbol: char) -> Option<Syl> {
        let (slot, index) = slot(symbol)?;
        let filled = (slot as usize..3).any(|s| self.part(s) != 0);
        if filled || self.tone() != 0 {
            return None;
        }
        Some(Syl(self.0 | (index << Self::SHIFTS[slot as usize])))
    }

    /// 解析「ㄋㄧˇ」這樣的音節。
    pub fn parse(text: &str) -> Option<Syl> {
        let mut syl = Syl(0);
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if let Some(t) = TONES.iter().position(|&m| m == c) {
                if chars.peek().is_some() {
                    return None;
                }
                syl = syl.with_tone(t as u16 + 1);
            } else {
                syl = syl.push(c)?;
            }
        }
        (syl.0 >> 3 != 0).then_some(syl)
    }

    /// 不含聲調的注音符號。
    pub fn symbols(self) -> impl Iterator<Item = char> {
        (0..3).filter_map(move |s| {
            let index = self.part(s) as u32;
            (index != 0).then(|| char::from_u32(Self::BASES[s] + index - 1).unwrap_or(' '))
        })
    }

    pub fn write(self, out: &mut String) {
        out.extend(self.symbols());
        if let Some(&mark) = TONES.get((self.tone() as usize).wrapping_sub(1)) {
            out.push(mark);
        }
    }
}

impl std::fmt::Display for Syl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = String::new();
        self.write(&mut s);
        f.write_str(&s)
    }
}

/// 多個音節以 - 連接成讀音。
pub fn join(readings: &[Syl]) -> String {
    let mut out = String::new();
    for (i, syl) in readings.iter().enumerate() {
        if i > 0 {
            out.push('-');
        }
        syl.write(&mut out);
    }
    out
}

pub fn parse_reading(reading: &str) -> Option<Vec<Syl>> {
    reading.split('-').map(Syl::parse).collect()
}

const DACHEN: [(char, char); 37] = [
    ('1', 'ㄅ'), ('q', 'ㄆ'), ('a', 'ㄇ'), ('z', 'ㄈ'),
    ('2', 'ㄉ'), ('w', 'ㄊ'), ('s', 'ㄋ'), ('x', 'ㄌ'),
    ('e', 'ㄍ'), ('d', 'ㄎ'), ('c', 'ㄏ'),
    ('r', 'ㄐ'), ('f', 'ㄑ'), ('v', 'ㄒ'),
    ('5', 'ㄓ'), ('t', 'ㄔ'), ('g', 'ㄕ'), ('b', 'ㄖ'),
    ('y', 'ㄗ'), ('h', 'ㄘ'), ('n', 'ㄙ'),
    ('u', 'ㄧ'), ('j', 'ㄨ'), ('m', 'ㄩ'),
    ('8', 'ㄚ'), ('i', 'ㄛ'), ('k', 'ㄜ'), (',', 'ㄝ'),
    ('9', 'ㄞ'), ('o', 'ㄟ'), ('l', 'ㄠ'), ('.', 'ㄡ'),
    ('0', 'ㄢ'), ('p', 'ㄣ'), (';', 'ㄤ'), ('/', 'ㄥ'),
    ('-', 'ㄦ'),
];

fn symbol_for_key(key: char) -> Option<char> {
    DACHEN.iter().find(|(k, _)| *k == key).map(|(_, s)| *s)
}

/// 聲調鍵 → 聲調（空白是一聲）。
pub(crate) fn tone_for_key(key: char) -> Option<u16> {
    TONE_KEYS.iter().position(|&k| k == key).map(|t| t as u16)
}

/// 把按鍵轉成依「聲母→介音→韻母」順序排列的注音；順序不對或有非注音鍵就回傳 None。
pub(crate) fn ordered_symbols(keys: &[Key]) -> Option<Syl> {
    if keys.is_empty() || keys.len() > 3 {
        return None;
    }
    keys.iter().try_fold(Syl(0), |syl, key| {
        if key.shifted {
            return None;
        }
        syl.push(symbol_for_key(key.ch)?)
    })
}

/// 打出一個音節（含聲調）要按的鍵；一聲以空白結尾。
pub(crate) fn keys_for(syl: Syl) -> Vec<Key> {
    let mut keys: Vec<Key> = syl
        .symbols()
        .filter_map(|s| DACHEN.iter().find(|(_, symbol)| *symbol == s))
        .map(|(k, _)| Key::new(*k))
        .collect();
    keys.push(Key::new(TONE_KEYS[syl.tone() as usize % 5]));
    keys
}
