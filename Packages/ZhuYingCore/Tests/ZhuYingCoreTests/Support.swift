@testable import ZhuYingCore

enum Fixture {
    private static let shared: Engine = try! Engine.load(memoryURL: nil)

    /// 每次都用全新的使用者記憶，測試之間互不影響。
    static func engine() -> Engine {
        Engine(lexicon: shared.lexicon, english: shared.english, memory: UserMemory(url: nil))
    }

    static let shiftedSymbols: Set<Character> = Set("<>?:\"{}|~!@#$%^&*()_+")

    static func keys(_ s: String) -> [Key] {
        s.map { c in
            Key(c, shifted: c.isUppercase || shiftedSymbols.contains(c))
        }
    }

    /// 大千鍵位反查：注音 → 按鍵。讀音音節以空白分隔，一聲不標。
    static let reverse: [Character: Character] = {
        var map: [Character: Character] = [:]
        for (k, v) in Dachen.symbols { map[v] = k }
        map["ˊ"] = "6"; map["ˇ"] = "3"; map["ˋ"] = "4"; map["˙"] = "7"
        return map
    }()

    static func dachen(_ reading: String) -> String {
        reading.split(whereSeparator: { $0 == " " || $0 == "-" }).map { syllable in
            let keys = String(syllable.map { reverse[$0]! })
            return "ˊˇˋ˙".contains(syllable.last!) ? keys : keys + " "
        }.joined()
    }
}

/// 模擬輸入法外殼：逐鍵輸入，遇到該送出的時機就送出。
final class Typist {
    let composer: Composer
    var committed = ""

    init(context: Language? = nil, engine: Engine = Fixture.engine()) {
        composer = Composer(engine: engine)
        composer.context = context
    }

    @discardableResult
    func type(_ s: String) -> Typist {
        for key in Fixture.keys(s) {
            composer.insert(key)
            if key.isSpace, composer.shouldCommitAfterSpace {
                committed += composer.commitAll()
            }
            committed += composer.commitOverflow()
        }
        return self
    }

    var display: String { composer.display.text }

    /// 已送出＋按 Enter 送出剩下的。
    func enter() -> String {
        committed + composer.commitAll()
    }
}
