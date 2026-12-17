import Foundation
import Testing
@testable import ZhuYingCore

/// 大量常用英文字與中文詞的判斷正確率。
@Suite struct AccuracyTests {
    static let englishWords: [String] = {
        let url = try! Engine.resource("english")
        return try! String(contentsOf: url, encoding: .utf8).split(separator: "\n").filter { !$0.hasPrefix("#") }
            .prefix(5000).map { String($0.split(separator: " ")[0]) }
    }()

    /// 常用多音節詞（每個讀音取最高分的詞）。
    static let chinesePhrases: [(text: String, reading: String)] = {
        let url = try! Engine.resource("lexicon")
        var seen = Set<String>()
        var list: [(String, String, Double)] = []
        for line in try! String(contentsOf: url, encoding: .utf8).split(separator: "\n") {
            let p = line.split(separator: " ")
            let reading = String(p[0])
            guard reading.contains("-"), seen.insert(reading).inserted, let score = Double(p[2]) else { continue }
            list.append((String(p[1]), reading, score))
        }
        return list.sorted { $0.2 > $1.2 }.prefix(3000).map { ($0.0, $0.1) }
    }()

    @Test(arguments: [Language?.none, .en, .zh])
    func englishWords(context: Language?) {
        var wrong: [String] = []
        var held: [String] = []
        for word in Self.englishWords {
            let t = Typist(context: context).type(word + " ")
            if t.committed.isEmpty { held.append(word) }
            if t.enter() != word + " " { wrong.append(word) }
        }
        let rate = 1 - Double(wrong.count) / Double(Self.englishWords.count)
        print("English (context \(String(describing: context))): \(String(format: "%.2f", rate * 100))% wrong: \(wrong.prefix(40)) held: \(held.prefix(40))")
        #expect(rate > (context == .zh ? 0.97 : 0.99))
    }

    @Test(arguments: [Language?.none, .en, .zh])
    func chinesePhrases(context: Language?) {
        var notChinese: [String] = []
        var exact = 0
        for (text, reading) in Self.chinesePhrases {
            let t = Typist(context: context).type(Fixture.dachen(reading))
            if t.composer.segments.allSatisfy({ $0.language == .zh }) && t.committed.isEmpty {
                if t.display == text { exact += 1 }
            } else {
                notChinese.append("\(text)→\(t.committed + t.display)")
            }
        }
        let n = Double(Self.chinesePhrases.count)
        let rate = 1 - Double(notChinese.count) / n
        print("Chinese (context \(String(describing: context))): detected \(String(format: "%.2f", rate * 100))%, exact \(String(format: "%.2f", Double(exact) / n * 100))% wrong: \(notChinese.prefix(40))")
        #expect(rate > 0.99)
    }

    @Test func englishSentences() {
        let sentences = [
            "i think we should go to the meeting tomorrow ",
            "can you send me the file before lunch ",
            "this is not what i expected at all ",
            "let me know if you have any questions ",
            "the quick brown fox jumps over the lazy dog ",
            "we need to fix this bug as soon as possible ",
            "so do you want to grab a coffee later ",
            "she said it was ok but i am not sure ",
        ]
        for s in sentences {
            #expect(Typist().type(s).committed == s)
        }
    }

    @Test func chineseSentences() {
        let sentences: [(String, String)] = [
            ("我今天要去開會", "ㄨㄛˇ ㄐㄧㄣ ㄊㄧㄢ ㄧㄠˋ ㄑㄩˋ ㄎㄞ ㄏㄨㄟˋ"),
            ("這個問題很重要", "ㄓㄜˋ ㄍㄜ˙ ㄨㄣˋ ㄊㄧˊ ㄏㄣˇ ㄓㄨㄥˋ ㄧㄠˋ"),
            ("我們明天見面", "ㄨㄛˇ ㄇㄣ˙ ㄇㄧㄥˊ ㄊㄧㄢ ㄐㄧㄢˋ ㄇㄧㄢˋ"),
            ("謝謝你的幫忙", "ㄒㄧㄝˋ ㄒㄧㄝ˙ ㄋㄧˇ ㄉㄜ˙ ㄅㄤ ㄇㄤˊ"),
        ]
        for (text, reading) in sentences {
            let t = Typist().type(Fixture.dachen(reading))
            #expect(t.display == text)
        }
    }
}
