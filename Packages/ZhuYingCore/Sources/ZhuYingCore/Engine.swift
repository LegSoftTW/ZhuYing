import Foundation

/// 中英混打判斷：把整串按鍵當成一張格子圖（中文詞、英文字、數字、標點都是邊），
/// 用 Viterbi 找出總分最高的切法。分數都是 log10 機率，中英文可以直接比較。
public final class Engine {
    struct Tuning {
        var switchPenalty = 1.0       // 中英切換
        var spaceScore = -1.5         // 沒被英文字吸收的空白
        var numberBase = -3.0
        var numberPerDigit = -0.3
        var singleLetterPenalty = 1.5 // a、i 以外的單一字母很少單獨當英文字
        var punctScore = -2.5
        var unknownBase = -6.0        // 字典外的英數字串
        var unknownPerChar = -0.4
        var userWordScore = -4.0      // 使用者打過的字典外英文字
        var pendingPenalty = 0.5      // 還沒打聲調的注音
        var prefixPenalty = 0.8       // 還沒打完的英文字
        var userPhraseBonus = 1.0
        var userLanguageBonus = 3.0
        var pinScore = 100.0
        var fallbackScore = -20.0
        var ambiguityMargin = 2.0
        var maxPhraseSyllables = 6
        var maxWordLength = 30
        var literalSlot = 7           // 原樣按鍵與注音放在候選窗第一頁最後兩格（第 8、9 個）
        var suggestMinLetters = 3     // 英文打到幾個字母才推薦
        var suggestMinSuffix = 2      // 補上的部分至少幾個字母
        var suggestMaxDrop = 0.7      // 中文補完後的詞最多比已打的詞少見多少
        var suggestMinScore = -6.5
    }

    public let lexicon: Lexicon
    public let english: EnglishModel
    public let memory: UserMemory
    var tuning = Tuning()

    public init(lexicon: Lexicon, english: EnglishModel, memory: UserMemory) {
        self.lexicon = lexicon
        self.english = english
        self.memory = memory
    }

    static func resource(_ name: String) throws -> URL {
        guard let url = Bundle.module.url(forResource: name, withExtension: "txt", subdirectory: "Resources") else {
            throw CocoaError(.fileNoSuchFile)
        }
        return url
    }

    public static func load(memoryURL: URL?) throws -> Engine {
        Engine(
            lexicon: try Lexicon(contentsOf: resource("lexicon")),
            english: try EnglishModel(contentsOf: resource("english")),
            memory: UserMemory(url: memoryURL)
        )
    }

    static let fullWidth: [Character: String] = [
        "<": "，", ">": "。", "?": "？", ":": "：", "!": "！",
        "(": "（", ")": "）", "{": "「", "}": "」",
    ]

    public static func fullWidthSymbol(_ c: Character) -> String {
        fullWidth[c] ?? String(c)
    }

    /// 先按 ` 再按這些鍵，一律輸出全形符號。
    static let backtickSymbols: [Character: Character] = {
        var map: [Character: Character] = [
            ",": "，", ".": "。", ";": "；", "'": "、", "\\": "、", "[": "「", "]": "」", "~": "～",
        ]
        for (key, symbol) in fullWidth { map[key] = symbol.first }
        return map
    }()

    public static func isBacktickSymbolKey(_ c: Character) -> Bool {
        backtickSymbols[c] != nil
    }

    // MARK: - 分析

    /// 一串按鍵的分析結果，供切段與候選字共用。
    struct Analysis {
        let keys: [Key]
        /// syllables[i]：從 i 開始的完整音節（以聲調鍵結尾）。
        let syllables: [(end: Int, reading: String)?]
        let edges: [[Segment]]
    }

    func analyze(_ keys: [Key], pins: [Segment]) -> Analysis {
        let n = keys.count
        let locked = lockedKeys(keys)
        var syllables: [(end: Int, reading: String)?] = Array(repeating: nil, count: n)
        for i in 0..<n {
            syllables[i] = syllable(keys, at: i, locked: locked)
        }
        var edges: [[Segment]] = Array(repeating: [], count: n)
        let literalLength = memory.longestKeys(for: .en)
        for i in 0..<n {
            edges[i] = makeEdges(keys, from: i, syllables: syllables, locked: locked, literalLength: literalLength)
        }
        for pin in pins where pin.range.upperBound <= n {
            edges[pin.range.lowerBound].append(pin)
        }
        return Analysis(keys: keys, syllables: syllables, edges: edges)
    }

    /// 按過 Shift 的字母所在的整個英文字，不能拿來組注音。
    private func lockedKeys(_ keys: [Key]) -> [Bool] {
        var locked = Array(repeating: false, count: keys.count)
        let isWord: (Key) -> Bool = { $0.isLetter || $0.char == "'" }
        for (i, key) in keys.enumerated() where key.shifted && key.isLetter {
            var lo = i, hi = i
            while lo > 0, isWord(keys[lo - 1]) { lo -= 1 }
            while hi + 1 < keys.count, isWord(keys[hi + 1]) { hi += 1 }
            for j in lo...hi { locked[j] = true }
        }
        return locked
    }

    private func syllable(_ keys: [Key], at i: Int, locked: [Bool]) -> (end: Int, reading: String)? {
        let n = keys.count
        var t = i + 1
        while t < n, t <= i + 3 {
            let key = keys[t]
            if !key.shifted, let tone = Dachen.tones[key.char] {
                guard !locked[i...t].contains(true),
                      let symbols = Dachen.orderedSymbols(keys[i..<t]) else { return nil }
                let reading = symbols + tone
                return lexicon.isSyllable(reading) ? (t + 1, reading) : nil
            }
            t += 1
        }
        return nil
    }

    private func makeEdges(_ keys: [Key], from i: Int, syllables: [(end: Int, reading: String)?], locked: [Bool],
                           literalLength: Int) -> [Segment] {
        let n = keys.count
        let key = keys[i]
        var out: [Segment] = []

        func add(_ range: Range<Int>, _ text: String, _ language: Language?, _ kind: Segment.Kind, _ score: Double, reading: String? = nil) {
            var score = score
            if let language, kind != .bopomofo, memory.language(for: rawText(keys[range])) == language {
                score += tuning.userLanguageBonus
            }
            out.append(Segment(range: range, text: text, language: language, kind: kind, reading: reading, score: score))
        }
        /// 英文類的邊可以順便吃掉後面一個空白。
        func addWithSpace(_ range: Range<Int>, _ text: String, _ language: Language?, _ kind: Segment.Kind, _ score: Double) {
            add(range, text, language, kind, score)
            let end = range.upperBound
            if end < n, keys[end].isSpace {
                add(range.lowerBound..<(end + 1), text + " ", language, kind, score)
            }
        }

        // 中文詞
        var pos = i
        var readings: [String] = []
        while readings.count < tuning.maxPhraseSyllables, pos < n, let s = syllables[pos] {
            readings.append(s.reading)
            pos = s.end
            let reading = readings.joined(separator: "-")
            if let best = bestPhrase(reading) {
                add(i..<pos, best.text, .zh, .phrase, best.score, reading: reading)
            }
        }

        // 還沒打聲調的注音（只會出現在最後）
        if n - i <= 3, !locked[i..<n].contains(true),
           let symbols = Dachen.orderedSymbols(keys[i..<n]),
           let best = lexicon.prefixBest[symbols] {
            add(i..<n, symbols, .zh, .bopomofo, best - tuning.pendingPenalty)
        }

        // 英文字
        if key.isWordChar, key.char != "-", key.char != "'" {
            var q = i
            while q < n, q - i < tuning.maxWordLength, keys[q].isWordChar {
                q += 1
                guard keys[q - 1].isLetter else { continue }
                let word = rawText(keys[i..<q])
                var score: Double
                var kind = Segment.Kind.word
                if let s = english.score(word) {
                    score = s
                    if word.count == 1, !"aAiI".contains(word) { score -= tuning.singleLetterPenalty }
                } else {
                    kind = .unknown
                    score = memory.wordCount(word) > 0
                        ? tuning.userWordScore
                        : tuning.unknownBase + tuning.unknownPerChar * Double(word.count)
                }
                if q == n, let p = english.prefixScore(word) {
                    score = max(score, p - tuning.prefixPenalty)
                }
                addWithSpace(i..<q, word, .en, kind, score)
            }
        }

        // 數字
        if key.isDigit {
            var q = i
            while q < n {
                let k = keys[q]
                if k.isDigit {
                    q += 1
                    let text = rawText(keys[i..<q])
                    addWithSpace(i..<q, text, nil, .number, tuning.numberBase + tuning.numberPerDigit * Double(text.count))
                } else if !k.shifted, k.char == "." || k.char == ",", q + 1 < n, keys[q + 1].isDigit {
                    q += 1
                } else {
                    break
                }
            }
        }

        // 標點與空白
        if !key.shifted, ",./;-'".contains(key.char) {
            addWithSpace(i..<(i + 1), String(key.char), .en, .punct, tuning.punctScore)
        }
        if key.isShiftedSymbol {
            add(i..<(i + 1), String(key.char), nil, .shiftedSymbol, 0)
        }
        if key.isSpace {
            add(i..<(i + 1), " ", nil, .space, tuning.spaceScore)
        }

        // 使用者選過原樣輸出的按鍵（例如「2. 」不要變成「都」）
        var q = i
        while q < n, q - i < literalLength {
            q += 1
            let raw = rawText(keys[i..<q])
            if memory.language(for: raw) == .en {
                add(i..<q, raw, .en, .unknown, tuning.userWordScore)
            }
        }

        // 保底：任何按鍵都能原樣輸出，確保一定有解
        add(i..<(i + 1), String(key.char), nil, .unknown, tuning.fallbackScore)
        return out
    }

    private func bestPhrase(_ reading: String) -> Lexicon.Entry? {
        let entries = lexicon.lookup(reading)
        guard var best = entries.first else { return nil }
        let user = memory.phrases(for: reading)
        guard !user.isEmpty else { return best }
        for entry in entries where user[entry.text] != nil {
            let score = max(entry.score, entries[0].score) + tuning.userPhraseBonus
            if score > best.score { best = Lexicon.Entry(text: entry.text, score: score) }
        }
        return best
    }

    func rawText(_ keys: ArraySlice<Key>) -> String {
        String(keys.map(\.char))
    }

    // MARK: - Viterbi

    enum Filter {
        case none
        case lastIsChinese   // 最後一段必須是中文
        case chineseOnly
        case nonChinese
    }

    func bestPath(_ analysis: Analysis, context: Language?, filter: Filter = .none) -> (segments: [Segment], score: Double)? {
        let n = analysis.keys.count
        guard n > 0 else { return ([], 0) }
        func index(_ l: Language?) -> Int { l == .zh ? 1 : l == .en ? 2 : 0 }

        var best = Array(repeating: [Double](repeating: -.infinity, count: 3), count: n + 1)
        var back = Array(repeating: [(Int, Int, Segment)?](repeating: nil, count: 3), count: n + 1)
        best[0][index(context)] = 0

        for i in 0..<n {
            for l in 0..<3 where best[i][l] > -.infinity {
                for e in analysis.edges[i] {
                    switch filter {
                    case .none: break
                    case .lastIsChinese:
                        if e.range.upperBound == n, e.language != .zh { continue }
                    case .chineseOnly:
                        if e.language != .zh { continue }
                    case .nonChinese:
                        if e.language == .zh { continue }
                    }
                    let nl = e.language == nil ? l : index(e.language)
                    let penalty = (e.language != nil && l != 0 && nl != l) ? tuning.switchPenalty : 0
                    let score = best[i][l] + e.score - penalty
                    let j = e.range.upperBound
                    if score > best[j][nl] {
                        best[j][nl] = score
                        back[j][nl] = (i, l, e)
                    }
                }
            }
        }

        guard let (endLang, score) = best[n].enumerated().max(by: { $0.element < $1.element }).map({ ($0.offset, $0.element) }),
              score > -.infinity else { return nil }
        var segments: [Segment] = []
        var j = n, l = endLang
        while j > 0, let (pi, pl, e) = back[j][l] {
            segments.append(e)
            j = pi
            l = pl
        }
        segments.reverse()
        resolveSymbols(&segments, context: context)
        return (segments, score)
    }

    /// Shift+符號：前文是中文就用全形。
    private func resolveSymbols(_ segments: inout [Segment], context: Language?) {
        var last = context
        for i in segments.indices {
            if let l = segments[i].language {
                last = l
            } else if segments[i].kind == .shiftedSymbol, last == .zh,
                      let c = segments[i].text.first, let full = Engine.fullWidth[c] {
                segments[i].text = full
            }
        }
    }

    // MARK: - 候選字

    /// `syllableStarts`：游標前連續中文音節的起點（由前到後），用來列出以游標結尾的各種長度詞。
    func candidates(_ analysis: Analysis, segment: Segment, syllableStarts: [Int]) -> [Candidate] {
        var list: [Candidate] = []
        let range = segment.range
        let keys = analysis.keys

        // 另一種語言的解讀
        var alternative: (Candidate, Bool)?
        let sub = analyze(Array(keys[range]), pins: [])
        if segment.language == .zh {
            if let alt = bestPath(sub, context: nil, filter: .nonChinese) {
                let text = alt.segments.map(\.text).joined()
                let isWord = alt.segments.count == 1 && alt.segments[0].kind == .word
                alternative = (Candidate(text: text, range: range, language: .en, reading: nil), isWord)
            }
        } else if let alt = bestPath(sub, context: nil, filter: .chineseOnly),
                  !alt.segments.contains(where: \.isPending) {
            let text = alt.segments.map(\.text).joined()
            let reading = alt.segments.count == 1 ? alt.segments[0].reading : nil
            alternative = (Candidate(text: text, range: range, language: .zh, reading: reading), true)
        }
        if let (alt, first) = alternative, first {
            list.append(alt)
        }

        if segment.language == .zh, !segment.isPending {
            // 以游標結尾的各種長度詞（長的在前）
            var starts: [(Int, [String])] = []
            var readings: [String] = []
            for start in syllableStarts.suffix(tuning.maxPhraseSyllables).reversed() {
                guard let s = analysis.syllables[start] else { break }
                readings.insert(s.reading, at: 0)
                starts.append((start, readings))
            }
            for (start, readings) in starts.reversed() {
                let reading = readings.joined(separator: "-")
                for entry in lexicon.lookup(reading).prefix(readings.count == 1 ? 60 : 10) where entry.score > -50 {
                    list.append(Candidate(text: entry.text, range: start..<range.upperBound, language: .zh, reading: reading))
                }
            }
            // 原樣按鍵與注音
            var literals = [Candidate(text: rawText(keys[range]), range: range, language: .en, reading: nil)]
            var symbols = ""
            var p = range.lowerBound
            while p < range.upperBound, let s = analysis.syllables[p] {
                symbols += s.reading
                p = s.end
            }
            if !symbols.isEmpty {
                literals.append(Candidate(text: symbols, range: range, language: .zh, reading: nil))
            }
            list.insert(contentsOf: literals, at: min(list.count, tuning.literalSlot))
        } else if segment.language != .zh {
            list.append(Candidate(text: segment.text, range: range, language: .en, reading: nil))
        }

        if let (alt, first) = alternative, !first {
            list.append(alt)
        }
        var seen = Set<String>()
        return list.filter { seen.insert("\($0.range)|\($0.text)").inserted }
    }
}
