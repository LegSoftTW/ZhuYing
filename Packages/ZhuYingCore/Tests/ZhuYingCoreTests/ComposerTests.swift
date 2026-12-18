import Testing
@testable import ZhuYingCore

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

    @Test func literalCandidates() {
        let engine = Fixture.engine()
        let t = Typist(engine: engine).type("2. ")
        #expect(t.display == "都")
        // 第一頁最後兩格：原樣按鍵與注音
        let list = t.composer.candidates()
        #expect(list[7].text == "2. ")
        #expect(list[8].text == "ㄉㄡ")
        t.composer.select(list[7])
        #expect(t.enter() == "2. ")
        // 選過一次，下次同樣的按鍵就是原樣
        #expect(Typist(engine: engine).type("2. ").display == "2. ")

        let b = Typist().type("2. ")
        b.composer.select(b.composer.candidates()[8])
        #expect(b.enter() == "ㄉㄡ")
        // 詞也能選回注音
        let p = Typist().type(Fixture.dachen("ㄋㄧˇ ㄏㄠˇ"))
        #expect(p.composer.candidates().contains { $0.text == "ㄋㄧˇㄏㄠˇ" })
    }

    @Test func settings() {
        // 關掉推薦就沒有補完，Tab 也不會改動組字區
        let t = Typist().type("inte")
        #expect(t.composer.suggestion != nil)
        t.composer.suggestsCompletions = false
        #expect(t.composer.suggestion == nil)
        t.composer.acceptSuggestion()
        #expect(t.display == "inte")
        // 清除學習記錄後回到預設判斷
        let engine = Fixture.engine()
        let a = Typist(engine: engine).type("2. ")
        a.composer.select(a.composer.candidates()[7])
        #expect(Typist(engine: engine).type("2. ").display == "2. ")
        engine.memory.clear()
        #expect(Typist(engine: engine).type("2. ").display == "都")
    }

    @Test func cursorAdvancesAfterSelection() {
        let t = Typist().type(Fixture.dachen("ㄋㄧˇ ㄏㄠˇ ㄇㄚ˙"))
        t.composer.moveToStart()
        t.composer.moveRight()
        #expect(t.composer.display.cursor == 1)
        t.composer.select(t.composer.candidates().first { $0.text == "妳" }!)
        #expect(t.display == "妳好嗎")
        #expect(t.composer.display.cursor == 2)
        // 接著按 ↓ 就是下一個字的候選
        #expect(t.composer.candidates().contains { $0.text == "郝" })
        // 已經在最後就留在最後
        let e = Typist().type("su3")
        e.composer.select(e.composer.candidates().first { $0.text == "妳" }!)
        #expect(e.composer.display.cursor == 1)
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

    @Test func backtickFullWidthSymbols() {
        #expect(Typist().type("su3cl3`,").display == "你好，")
        // 英文前文也一律全形
        #expect(Typist(context: .en).type("hello`.").display == "hello。")
        #expect(Typist().type("`[su3cl3`]").display == "「你好」")
        #expect(Typist().type("su3`?").display == "你？")
        // 後面不是符號鍵時，` 照原樣輸出
        #expect(Typist().type("`ls ").enter() == "`ls ")
        let t = Typist().type("`,")
        #expect(t.composer.isSingleSymbol)
        #expect(t.enter() == "，")
    }

    @Test func englishSuggestion() {
        let t = Typist().type("inte")
        #expect(t.composer.suggestion?.text == "rnational")
        t.composer.acceptSuggestion()
        #expect(t.display == "international")
        #expect(t.composer.suggestion == nil)
        t.type(" ")
        #expect(t.committed == "international ")
        // 大寫照著補
        #expect(Typist().type("INTE").composer.suggestion?.text == "RNATIONAL")
        // 已經是更常用的字、字母太少、游標不在最後都不推薦
        #expect(Typist().type("the").composer.suggestion == nil)
        #expect(Typist().type("in").composer.suggestion == nil)
        let m = Typist().type("su3inte")
        m.composer.moveLeft()
        #expect(m.composer.suggestion == nil)
    }

    @Test func chineseSuggestion() {
        let t = Typist().type(Fixture.dachen("ㄖㄣˊ ㄍㄨㄥ"))
        #expect(t.display == "人工")
        #expect(t.composer.suggestion?.text == "智慧")
        t.composer.acceptSuggestion()
        #expect(t.display == "人工智慧")
        #expect(t.enter() == "人工智慧")
        // 前面還有別的字也能補
        let s = Typist().type(Fixture.dachen("ㄨㄛˇ ㄉㄜ˙ ㄒㄧㄣˋ ㄩㄥˋ"))
        #expect(s.composer.suggestion?.text == "卡")
        s.composer.acceptSuggestion()
        #expect(s.enter() == "我的信用卡")
        // 只多一個虛詞、或補完後少見很多的不推薦
        #expect(Typist().type(Fixture.dachen("ㄐㄧㄣ ㄊㄧㄢ")).composer.suggestion == nil)
        // 注音還沒打完時不推薦
        #expect(Typist().type(Fixture.dachen("ㄖㄣˊ ㄍㄨㄥ") + "5").composer.suggestion == nil)
    }
}
