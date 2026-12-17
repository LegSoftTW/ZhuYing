import Foundation

/// 中文詞庫：讀音（音節以 - 連接）→ 詞與 log10 機率。
public final class Lexicon: @unchecked Sendable {
    public struct Entry: Sendable {
        public let text: String
        public let score: Double
    }

    private var entries: [String: [Entry]] = [:]
    /// 單一音節（含聲調）。
    private(set) var syllables: Set<String> = []
    /// 不含聲調的注音前綴 → 以此開頭的常用字中最高分。
    private(set) var prefixBest: [String: Double] = [:]

    public init(contentsOf url: URL) throws {
        let data = try Data(contentsOf: url)
        data.withUnsafeBytes { raw in
            let bytes = raw.bindMemory(to: UInt8.self)
            var lineStart = 0
            let count = bytes.count
            while lineStart < count {
                var end = lineStart
                while end < count, bytes[end] != 0x0A { end += 1 }
                parseLine(UnsafeBufferPointer(rebasing: bytes[lineStart..<end]))
                lineStart = end + 1
            }
        }
        buildIndexes()
    }

    private func parseLine(_ line: UnsafeBufferPointer<UInt8>) {
        guard let s1 = line.firstIndex(of: 0x20) else { return }
        guard let s2 = line[(s1 + 1)...].firstIndex(of: 0x20) else { return }
        let reading = String(decoding: UnsafeBufferPointer(rebasing: line[..<s1]), as: UTF8.self)
        let text = String(decoding: UnsafeBufferPointer(rebasing: line[(s1 + 1)..<s2]), as: UTF8.self)
        let scoreString = String(decoding: UnsafeBufferPointer(rebasing: line[(s2 + 1)...]), as: UTF8.self)
        guard let score = Double(scoreString) else { return }
        entries[reading, default: []].append(Entry(text: text, score: score))
    }

    private func buildIndexes() {
        for (reading, list) in entries where !reading.contains("-") {
            syllables.insert(reading)
            guard let best = list.first?.score, best > -8 else { continue }
            let symbols = reading.filter { !"ˊˇˋ˙".contains($0) }
            var prefix = ""
            for s in symbols {
                prefix.append(s)
                prefixBest[prefix] = max(prefixBest[prefix] ?? -.infinity, best)
            }
        }
    }

    /// 依分數由高到低。
    public func lookup(_ reading: String) -> [Entry] {
        entries[reading] ?? []
    }

    func isSyllable(_ reading: String) -> Bool {
        syllables.contains(reading)
    }
}
