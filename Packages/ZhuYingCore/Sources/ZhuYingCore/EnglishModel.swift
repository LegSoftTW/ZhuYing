import Foundation

/// 英文字頻：小寫單字 → log10 機率（Zipf − 9）。
public final class EnglishModel: @unchecked Sendable {
    private var words: [String: Double] = [:]
    /// 單字前綴 → 以此開頭、比它長的單字中最常用的（只收常用字）。
    private var prefixBest: [String: (word: String, score: Double)] = [:]

    public init(contentsOf url: URL) throws {
        let text = try String(contentsOf: url, encoding: .utf8)
        for line in text.split(separator: "\n") where !line.hasPrefix("#") {
            let parts = line.split(separator: " ")
            guard parts.count == 2, let zipf = Double(parts[1]) else { continue }
            let word = String(parts[0])
            let score = zipf - 9
            words[word] = score
            guard zipf >= 3 else { continue }
            var prefix = ""
            for c in word.dropLast() {
                prefix.append(c)
                if score > prefixBest[prefix]?.score ?? -.infinity {
                    prefixBest[prefix] = (word, score)
                }
            }
        }
    }

    public func score(_ word: String) -> Double? {
        words[word.lowercased()]
    }

    func prefixScore(_ prefix: String) -> Double? {
        prefixBest[prefix.lowercased()]?.score
    }

    /// 以 `prefix` 開頭、最常用的較長單字；`prefix` 本身就是更常用的字時不補。
    func completion(of prefix: String) -> String? {
        let key = prefix.lowercased()
        guard let best = prefixBest[key], best.score > words[key] ?? -.infinity else { return nil }
        return best.word
    }
}
