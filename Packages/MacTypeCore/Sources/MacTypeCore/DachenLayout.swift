/// 大千標準注音鍵盤。
enum Dachen {
    static let symbols: [Character: Character] = [
        "1": "ㄅ", "q": "ㄆ", "a": "ㄇ", "z": "ㄈ",
        "2": "ㄉ", "w": "ㄊ", "s": "ㄋ", "x": "ㄌ",
        "e": "ㄍ", "d": "ㄎ", "c": "ㄏ",
        "r": "ㄐ", "f": "ㄑ", "v": "ㄒ",
        "5": "ㄓ", "t": "ㄔ", "g": "ㄕ", "b": "ㄖ",
        "y": "ㄗ", "h": "ㄘ", "n": "ㄙ",
        "u": "ㄧ", "j": "ㄨ", "m": "ㄩ",
        "8": "ㄚ", "i": "ㄛ", "k": "ㄜ", ",": "ㄝ",
        "9": "ㄞ", "o": "ㄟ", "l": "ㄠ", ".": "ㄡ",
        "0": "ㄢ", "p": "ㄣ", ";": "ㄤ", "/": "ㄥ",
        "-": "ㄦ",
    ]

    /// 聲調鍵 → 詞庫裡的聲調記號（一聲不標）。
    static let tones: [Character: String] = [" ": "", "6": "ˊ", "3": "ˇ", "4": "ˋ", "7": "˙"]

    private static let keyForSymbol: [Character: Character] = {
        var map = Dictionary(uniqueKeysWithValues: symbols.map { ($1, $0) })
        for (key, tone) in tones { if let t = tone.first { map[t] = key } }
        return map
    }()

    /// 打出一個音節（含聲調）要按的鍵；一聲以空白結尾。
    static func keys(for syllable: String) -> [Key]? {
        var out: [Key] = []
        for s in syllable {
            guard let k = keyForSymbol[s] else { return nil }
            out.append(Key(k))
        }
        if let last = syllable.last, !"ˊˇˋ˙".contains(last) { out.append(Key(" ")) }
        return out
    }

    private static let initials: Set<Character> = Set("ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐㄑㄒㄓㄔㄕㄖㄗㄘㄙ")
    private static let medials: Set<Character> = Set("ㄧㄨㄩ")

    /// 0 聲母、1 介音、2 韻母。
    static func slot(_ s: Character) -> Int {
        if initials.contains(s) { return 0 }
        if medials.contains(s) { return 1 }
        return 2
    }

    /// 把按鍵轉成依「聲母→介音→韻母」順序排列的注音；順序不對或有非注音鍵就回傳 nil。
    static func orderedSymbols(_ keys: ArraySlice<Key>) -> String? {
        guard !keys.isEmpty, keys.count <= 3 else { return nil }
        var last = -1
        var out = ""
        for key in keys {
            guard !key.shifted, let s = symbols[key.char] else { return nil }
            let slot = slot(s)
            guard slot > last else { return nil }
            last = slot
            out.append(s)
        }
        return out
    }
}
