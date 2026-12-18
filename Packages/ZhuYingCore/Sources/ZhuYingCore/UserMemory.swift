import Foundation

/// 記住使用者選過的詞與中英判斷，存成 JSON。
public final class UserMemory {
    private struct Store: Codable {
        var phrases: [String: [String: Int]] = [:]   // 讀音 → 詞 → 次數
        var languages: [String: Language] = [:]       // 按鍵字串 → 偏好語言
        var words: [String: Int] = [:]                // 字典外的英文字 → 次數
    }

    private var store = Store()
    private let lock = NSLock()
    private let url: URL?

    /// `url` 為 nil 時只存在記憶體（測試用）。
    public init(url: URL?) {
        self.url = url
        if let url, let data = try? Data(contentsOf: url),
           let decoded = try? JSONDecoder().decode(Store.self, from: data) {
            store = decoded
        }
    }

    public static var defaultURL: URL {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("ZhuYing/user.json")
    }

    func phrases(for reading: String) -> [String: Int] {
        lock.withLock { store.phrases[reading] ?? [:] }
    }

    func language(for keys: String) -> Language? {
        lock.withLock { store.languages[keys] }
    }

    /// 偏好某種語言的按鍵字串中最長的長度（沒有就是 0）。
    func longestKeys(for language: Language) -> Int {
        lock.withLock { store.languages.filter { $0.value == language }.keys.map(\.count).max() ?? 0 }
    }

    func wordCount(_ word: String) -> Int {
        lock.withLock { store.words[word.lowercased()] ?? 0 }
    }

    func recordPhrase(_ text: String, reading: String) {
        lock.withLock { store.phrases[reading, default: [:]][text, default: 0] += 1 }
    }

    func recordLanguage(_ language: Language, keys: String) {
        lock.withLock { store.languages[keys] = language }
    }

    func recordWord(_ word: String) {
        lock.withLock { store.words[word.lowercased(), default: 0] += 1 }
    }

    /// 清掉所有學習記錄。
    public func clear() {
        lock.withLock { store = Store() }
        save()
    }

    func save() {
        guard let url else { return }
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        if let data = lock.withLock({ try? JSONEncoder().encode(store) }) {
            try? data.write(to: url, options: .atomic)
        }
    }
}
