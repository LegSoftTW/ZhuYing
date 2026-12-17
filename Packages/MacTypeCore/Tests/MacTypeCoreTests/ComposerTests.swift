import Testing
@testable import MacTypeCore

@Suite struct ComposerTests {
    @Test func chinese() {
        #expect(Typist().type("su3cl3").display == "你好")
        #expect(Typist().type(Fixture.dachen("ㄐㄧㄣ ㄊㄧㄢ ㄊㄧㄢ ㄑㄧˋ ㄏㄣˇ ㄏㄠˇ")).display == "今天天氣很好")
    }

    @Test func englishCommitsOnSpace() {
        let t = Typist().type("hello ")
        #expect(t.committed == "hello ")
        #expect(t.composer.isEmpty)
        #expect(Typist().type("this is a simple test ").committed == "this is a simple test ")
    }

    @Test func numbers() {
        #expect(Typist().type("2026").display == "2026")
    }

    @Test func shiftLocksEnglish() {
        #expect(Typist().type("Hello").display == "Hello")
        #expect(Typist().type("Hello ").committed == "Hello ")
        // 按過 Shift 的字整個是英文，即使後半能拼成注音
        #expect(Typist().type("Su3").display == "Su3")
        #expect(Typist().type("iPhone ").committed == "iPhone ")
    }

    @Test func ambiguousFollowsContext() {
        let zh = Typist(context: .zh).type("up ")
        #expect(zh.display == "因")
        #expect(zh.committed.isEmpty)
        // 英文前文時顯示 up，但有歧義所以先留在組字區，下一個明確的英文字一起送出
        let en = Typist(context: .en).type("up ")
        #expect(en.display == "up ")
        en.type("and ")
        #expect(en.committed == "up and ")
    }

    @Test func tabTogglesLanguage() {
        let t = Typist(context: .zh).type("up ")
        t.composer.toggleLanguage()
        #expect(t.display == "up ")
        t.composer.toggleLanguage()
        #expect(t.display == "因")
    }

    @Test func mixedSentence() {
        let t = Typist().type(Fixture.dachen("ㄨㄛˇ ㄐㄧㄣ ㄊㄧㄢ ㄧㄠˋ") + "meeting")
        #expect(t.display == "我今天要meeting")
        t.type(" ")
        #expect(t.committed == "我今天要meeting ")
    }

    @Test func englishThenChinese() {
        let t = Typist().type("ok " + Fixture.dachen("ㄨㄛˇ ㄓ ㄉㄠˋ ㄌㄜ˙"))
        #expect(t.enter() == "ok 我知道了")
    }

    @Test func shiftedPunctuationFollowsContext() {
        #expect(Typist().type("su3cl3<").display == "你好，")
        #expect(Typist().type("hello<").display == "hello<")
        #expect(Typist().type(Fixture.dachen("ㄏㄠˇ ㄇㄚ˙") + "?").display == "好嗎？")
    }

    @Test func punctuationAfterEnglish() {
        #expect(Typist().type("hello, world ").committed == "hello, world ")
    }

    @Test func pendingBopomofo() {
        #expect(Typist().type("su").display == "ㄋㄧ")
        // Enter 時沒打完的注音以原按鍵送出
        #expect(Typist().type("su").enter() == "su")
    }

    @Test func backspace() {
        let t = Typist().type("su3cl3")
        t.composer.backspace()
        #expect(t.display == "你ㄏㄠ")
        t.composer.backspace()
        t.composer.backspace()
        #expect(t.display == "你")
    }

    @Test func candidates() {
        let t = Typist().type("su3")
        let list = t.composer.candidates()
        #expect(list.contains { $0.text == "妳" })
        let pick = list.first { $0.text == "妳" }!
        t.composer.select(pick)
        #expect(t.display == "妳")
        // 判斷成中文時，第一個候選是英文解讀
        let z = Typist(context: .zh).type("up ")
        #expect(z.composer.candidates().first?.text == "up ")
    }

    @Test func cursorMovement() {
        let t = Typist().type("su3cl3")
        t.composer.moveLeft()
        #expect(t.composer.display.cursor == 1)
        t.composer.moveToStart()
        #expect(t.composer.display.cursor == 0)
    }

    @Test func longBufferAutoCommits() {
        let t = Typist().type(String(repeating: "su3", count: 30))
        #expect(!t.committed.isEmpty)
        #expect(t.composer.keys.count <= Composer.maxKeys)
    }
}
