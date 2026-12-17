import Foundation

/// 英文字頻：小寫單字 → log10 機率（Zipf − 9）。
public final class EnglishModel: @unchecked Sendable {
    private var words: [String: Double] = [:]
    /// 單字前綴 → 以此開頭的單字中最高分（只收常用字）。
    private var prefixBest: [String: Double] = [:]

    public init(contentsOf url: URL) throws {
        let text = try String(contentsOf: url, encoding: .utf8)
        for line in text.split(separator: "\n") {
            let parts = line.split(separator: " ")
            guard parts.count == 2, let zipf = Double(parts[1]) else { continue }
            let word = String(parts[0])
            let score = zipf - 9
            words[word] = score
            guard zipf >= 3 else { continue }
            var prefix = ""
            for c in word.prefix(10) {
                prefix.append(c)
                if prefix.count < word.count {
                    prefixBest[prefix] = max(prefixBest[prefix] ?? -.infinity, score)
                }
            }
        }
    }

    public func score(_ word: String) -> Double? {
        words[word.lowercased()]
    }

    func prefixScore(_ prefix: String) -> Double? {
        prefixBest[prefix.lowercased()]
    }
}
