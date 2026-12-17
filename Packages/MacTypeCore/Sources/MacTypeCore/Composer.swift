import Foundation

/// 組字區狀態：原始按鍵、游標、使用者選定的段落，以及目前的最佳判斷。
public final class Composer {
    public private(set) var keys: [Key] = []
    /// 游標位置（按鍵索引）。
    public private(set) var cursor = 0
    public private(set) var segments: [Segment] = []
    /// 前一次送出的文字是中文還是英文，作為判斷的前文。
    public var context: Language?

    private var pins: [Segment] = []
    private var analysis: Engine.Analysis?
    private let engine: Engine

    static let maxKeys = 60
    static let keysAfterAutoCommit = 40

    public init(engine: Engine) {
        self.engine = engine
    }

    public var isEmpty: Bool { keys.isEmpty }

    // MARK: - 編輯

    public func insert(_ key: Key) {
        pins = pins.compactMap { pin in
            if pin.range.upperBound <= cursor { return pin }
            if pin.range.lowerBound >= cursor { return pin.shifted(by: 1) }
            return nil
        }
        keys.insert(key, at: cursor)
        cursor += 1
        update()
    }

    public func backspace() {
        guard cursor > 0 else { return }
        let start = cursor == keys.count ? cursor - 1 : previousBoundary()
        remove(start..<cursor)
    }

    public func moveLeft() {
        cursor = previousBoundary()
    }

    public func moveRight() {
        cursor = boundaries().first { $0 > cursor } ?? keys.count
    }

    public func moveToStart() { cursor = 0 }
    public func moveToEnd() { cursor = keys.count }

    public func clear() {
        keys = []
        pins = []
        cursor = 0
        update()
    }

    private func remove(_ range: Range<Int>) {
        pins = pins.compactMap { pin in
            if pin.range.upperBound <= range.lowerBound { return pin }
            if pin.range.lowerBound >= range.upperBound { return pin.shifted(by: -range.count) }
            return nil
        }
        keys.removeSubrange(range)
        cursor = range.lowerBound
        update()
    }

    private func update() {
        let a = engine.analyze(keys, pins: pins)
        analysis = a
        segments = engine.bestPath(a, context: context)?.segments ?? []
    }

    // MARK: - 顯示

    /// 組字區要顯示的文字與游標位置（UTF-16 offset）。
    public var display: (text: String, cursor: Int) {
        var text = ""
        var cursorOffset: Int?
        for segment in segments {
            if cursorOffset == nil, segment.range.contains(cursor), segment.range.lowerBound != cursor {
                // 游標在一段中文詞中間：依音節數對應到字
                let inner = syllableStarts(in: segment).filter { $0 <= cursor }.count
                let chars = segment.text.prefix(max(inner, 0))
                cursorOffset = text.utf16.count + String(chars).utf16.count
            }
            if cursorOffset == nil, segment.range.lowerBound == cursor {
                cursorOffset = text.utf16.count
            }
            text += segment.text
        }
        return (text, cursorOffset ?? text.utf16.count)
    }

    /// 游標可以停的位置：段落邊界，以及中文詞裡每個音節的邊界。
    private func boundaries() -> [Int] {
        var result: Set<Int> = [0, keys.count]
        for segment in segments {
            result.insert(segment.range.lowerBound)
            if segment.language == .zh {
                result.formUnion(syllableStarts(in: segment))
            }
        }
        return result.sorted()
    }

    private func syllableStarts(in segment: Segment) -> [Int] {
        guard let a = analysis, segment.language == .zh, !segment.isPending else { return [] }
        var starts: [Int] = []
        var p = segment.range.lowerBound
        while p < segment.range.upperBound, let s = a.syllables[p] {
            starts.append(p)
            p = s.end
        }
        return starts.dropFirst().map { $0 }
    }

    private func previousBoundary() -> Int {
        boundaries().last { $0 < cursor } ?? 0
    }

    // MARK: - 候選字

    /// 游標前一段（游標在最前面時為第一段）的候選字；另一種語言的解讀排第一。
    public func candidates() -> [Candidate] {
        guard let a = analysis, let segment = segmentAtCursor(),
              let index = segments.firstIndex(of: segment) else { return [] }
        var starts: [Int] = []
        for s in segments[...index].reversed() {
            guard s.language == .zh, !s.isPending else { break }
            starts.insert(contentsOf: [s.range.lowerBound] + syllableStarts(in: s), at: 0)
        }
        return engine.candidates(a, segment: segment, syllableStarts: starts)
    }

    public func select(_ candidate: Candidate) {
        let current = segmentAtCursor()
        pins.removeAll { $0.range.overlaps(candidate.range) }
        pins.append(Segment(range: candidate.range, text: candidate.text, language: candidate.language,
                            kind: .pinned, reading: candidate.reading, score: engine.tuning.pinScore))
        if candidate.language == .zh, let reading = candidate.reading {
            engine.memory.recordPhrase(candidate.text, reading: reading)
        }
        if let current, current.language != candidate.language || current.language == nil {
            engine.memory.recordLanguage(candidate.language, keys: engine.rawText(keys[candidate.range]))
        }
        cursor = max(cursor, candidate.range.upperBound)
        update()
    }

    /// Tab：游標前一段改用另一種語言的解讀。
    public func toggleLanguage() {
        guard let segment = segmentAtCursor(), let first = candidates().first,
              first.language != segment.language || segment.language == nil,
              first.range == segment.range else { return }
        select(first)
    }

    private func segmentAtCursor() -> Segment? {
        if cursor == 0 { return segments.first }
        return segments.first { $0.range.upperBound == cursor }
            ?? segments.first { $0.range.contains(cursor - 1) }
    }

    // MARK: - 送出

    /// 剛打了空白，且最後一段明確是英文時，就直接送出整個組字區。
    public var shouldCommitAfterSpace: Bool {
        guard cursor == keys.count, keys.last?.isSpace == true,
              let last = segments.last, last.range.upperBound == keys.count,
              [.word, .unknown, .number, .punct, .pinned].contains(last.kind),
              last.language != .zh, last.text.hasSuffix(" ") else { return false }
        if last.kind == .pinned { return true }
        guard let a = analysis, let best = engine.bestPath(a, context: context) else { return false }
        guard let alt = engine.bestPath(a, context: context, filter: .lastIsChinese) else { return true }
        return best.score - alt.score >= engine.tuning.ambiguityMargin
    }

    /// 送出整個組字區；還沒打聲調的注音以原本的按鍵送出。
    public func commitAll() -> String {
        commit(upTo: segments.count)
    }

    /// 組字區太長時，送出前面的段落，回傳要送出的文字（沒有則為空字串）。
    public func commitOverflow() -> String {
        guard keys.count > Composer.maxKeys else { return "" }
        var count = 0
        for (i, segment) in segments.enumerated() {
            if keys.count - segment.range.upperBound <= Composer.keysAfterAutoCommit {
                count = i + 1
                break
            }
        }
        return commit(upTo: count)
    }

    private func commit(upTo count: Int) -> String {
        let committed = segments.prefix(count)
        guard let end = committed.last?.range.upperBound else { return "" }
        var text = ""
        for segment in committed {
            if segment.isPending {
                text += engine.rawText(keys[segment.range])
            } else {
                text += segment.text
                if segment.kind == .unknown, segment.language == .en,
                   segment.text.trimmingCharacters(in: .whitespaces).count >= 2 {
                    engine.memory.recordWord(segment.text.trimmingCharacters(in: .whitespaces))
                }
            }
            if let l = segment.language, !segment.isPending { context = l }
        }
        engine.memory.save()
        if end == keys.count {
            clear()
        } else {
            remove(0..<end)
            cursor = keys.count
        }
        return text
    }
}

extension Segment {
    func shifted(by delta: Int) -> Segment {
        Segment(range: (range.lowerBound + delta)..<(range.upperBound + delta), text: text,
                language: language, kind: kind, reading: reading, score: score)
    }
}
