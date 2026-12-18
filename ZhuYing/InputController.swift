import Cocoa
import InputMethodKit
import ZhuYingCore

@objc(ZhuYingInputController)
final class InputController: IMKInputController {
    private lazy var composer = Composer(engine: Shared.engine)
    private var candidateList: [Candidate] = []
    private var suggestionGeneration = 0

    /// 英數模式：按鍵全部原樣輸出。短按 Shift 切換，所有 app 共用。
    private static var englishOnly = false
    private static var shiftDownAt: TimeInterval?
    private static let shiftTapLimit: TimeInterval = 0.4
    private static let pointerMonitor: Any? = NSEvent.addGlobalMonitorForEvents(
        matching: [.leftMouseDown, .rightMouseDown, .otherMouseDown, .scrollWheel]) { _ in
        shiftDownAt = nil
        SuggestionBubble.shared.hide()
    }

    private enum KeyCode {
        static let enter: UInt16 = 36, keypadEnter: UInt16 = 76, tab: UInt16 = 48
        static let delete: UInt16 = 51, forwardDelete: UInt16 = 117, escape: UInt16 = 53
        static let left: UInt16 = 123, right: UInt16 = 124, down: UInt16 = 125, up: UInt16 = 126
        static let home: UInt16 = 115, end: UInt16 = 119, pageUp: UInt16 = 116, pageDown: UInt16 = 121
        static let space: UInt16 = 49
        static let leftShift: UInt16 = 56, rightShift: UInt16 = 60
        /// 數字鍵盤上會輸出字元的鍵：0–9 . * + - / = 與 Clear（不含 Enter）。
        static let keypad: Set<UInt16> = [65, 67, 69, 71, 75, 78, 81, 82, 83, 84, 85, 86, 87, 88, 89, 91, 92]
    }

    override func recognizedEvents(_ sender: Any!) -> Int {
        Int(NSEvent.EventTypeMask([.keyDown, .flagsChanged]).rawValue)
    }

    // MARK: - 輸入法選單

    override func menu() -> NSMenu! {
        let menu = NSMenu()
        func add(_ title: String, _ action: Selector, checked: Bool? = nil) {
            let item = menu.addItem(withTitle: title, action: action, keyEquivalent: "")
            if let checked { item.state = checked ? .on : .off }
        }
        add("推薦詞", #selector(toggleSuggestions(_:)), checked: Settings.suggestions)
        add("短按 Shift 切換英數", #selector(toggleShiftTogglesEnglish(_:)), checked: Settings.shiftTogglesEnglish)
        add("清除學習記錄…", #selector(clearMemory(_:)))
        menu.addItem(.separator())
        add("自動檢查更新", #selector(toggleAutomaticUpdates(_:)), checked: Updater.shared.automaticallyChecks)
        add("檢查更新…", #selector(checkForUpdates(_:)))
        let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? ""
        let about = menu.addItem(withTitle: "注英 \(version)", action: nil, keyEquivalent: "")
        about.isEnabled = false
        return menu
    }

    @objc private func toggleSuggestions(_ sender: Any?) {
        Settings.suggestions.toggle()
        SuggestionBubble.shared.hide()
    }

    @objc private func toggleShiftTogglesEnglish(_ sender: Any?) {
        Settings.shiftTogglesEnglish.toggle()
        Self.englishOnly = false
    }

    @objc private func clearMemory(_ sender: Any?) {
        NSApp.activate()
        let alert = NSAlert()
        alert.messageText = "清除學習記錄？"
        alert.informativeText = "選過的字與中英判斷會全部清掉，無法復原。"
        alert.addButton(withTitle: "清除").hasDestructiveAction = true
        alert.addButton(withTitle: "取消")
        if alert.runModal() == .alertFirstButtonReturn {
            Shared.engine.memory.clear()
        }
    }

    @objc private func toggleAutomaticUpdates(_ sender: Any?) {
        Updater.shared.automaticallyChecks.toggle()
    }

    @objc private func checkForUpdates(_ sender: Any?) {
        Updater.shared.checkForUpdates()
    }

    override func activateServer(_ sender: Any!) {
        _ = Self.pointerMonitor
        (sender as? IMKTextInput)?.overrideKeyboard(withKeyboardNamed: "com.apple.keylayout.ABC")
    }

    override func deactivateServer(_ sender: Any!) {
        Self.shiftDownAt = nil
        hideCandidates()
        commitAll(sender as? IMKTextInput)
    }

    override func commitComposition(_ sender: Any!) {
        hideCandidates()
        commitAll(sender as? IMKTextInput)
    }

    // MARK: - 按鍵

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event, let client = sender as? IMKTextInput else { return false }
        if event.type == .flagsChanged {
            handleModifiers(event, client: client)
            return false
        }
        guard event.type == .keyDown else { return false }
        Self.shiftDownAt = nil
        if Self.englishOnly { return false }
        composer.suggestsCompletions = Settings.suggestions

        // 數字鍵盤一律輸出原字元，也不拿來選候選字
        if KeyCode.keypad.contains(event.keyCode) {
            hideCandidates()
            commitAll(client)
            return false
        }

        if CandidatePanel.shared.isVisible {
            if handleCandidateKey(event, client: client) { return true }
            hideCandidates()
        }

        let flags = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        if !flags.isDisjoint(with: [.command, .control, .option]) || flags.contains(.capsLock) {
            commitAll(client)
            return false
        }

        if !composer.isEmpty, handleEditingKey(event.keyCode, client: client) {
            return true
        }

        guard let chars = event.characters, chars.count == 1, let c = chars.first, c.isASCII,
              let ascii = c.asciiValue, ascii >= 0x20, ascii < 0x7F else {
            commitAll(client)
            return false
        }

        let shifted = flags.contains(.shift)
        let key = Key(c == " " ? " " : c, shifted: shifted && c != " ")
        guard isComposable(key) || (composer.awaitsSymbol && Engine.isBacktickSymbolKey(c)) else {
            commitAll(client)
            return false
        }

        if composer.isEmpty {
            if key.char == " " { return false }
            if shifted && !c.isLetter {
                insert(composer.context == .zh ? Engine.fullWidthSymbol(c) : String(c), client: client)
                return true
            }
        }

        composer.insert(key)
        if composer.isSingleSymbol || (key.char == " " && composer.shouldCommitAfterSpace) {
            commitAll(client)
            return true
        }
        let overflow = composer.commitOverflow()
        if !overflow.isEmpty { insert(overflow, client: client) }
        updateMarkedText(client)
        return true
    }

    private func isComposable(_ key: Key) -> Bool {
        if key.shifted { return true }
        let c = key.char
        return c == " " || ("a"..."z").contains(c) || ("0"..."9").contains(c) || ",./;-'`".contains(c)
    }

    /// 單獨短按一下 Shift（中間沒按其他鍵、沒點滑鼠）就切換英數模式。
    private func handleModifiers(_ event: NSEvent, client: IMKTextInput) {
        let flags = event.modifierFlags.intersection([.shift, .control, .option, .command])
        let isShift = event.keyCode == KeyCode.leftShift || event.keyCode == KeyCode.rightShift
        if isShift, flags == .shift {
            Self.shiftDownAt = event.timestamp
            return
        }
        defer { Self.shiftDownAt = nil }
        guard isShift, flags.isEmpty, Settings.shiftTogglesEnglish, let down = Self.shiftDownAt,
              event.timestamp - down < Self.shiftTapLimit else { return }
        hideCandidates()
        commitAll(client)
        Self.englishOnly.toggle()
        ModeBadge.shared.show(Self.englishOnly ? "A" : "注", near: caretRect(client))
    }

    /// 沒有組字區時的游標位置；app 不回報就用滑鼠位置。
    private func caretRect(_ client: IMKTextInput) -> NSRect {
        var rect = NSRect.zero
        client.attributes(forCharacterIndex: 0, lineHeightRectangle: &rect)
        if rect.height > 0, rect.origin != .zero { return rect }
        let selection = client.selectedRange()
        if selection.location != NSNotFound {
            var actual = NSRange()
            rect = client.firstRect(forCharacterRange: NSRange(location: selection.location, length: 0), actualRange: &actual)
            if rect.height > 0, rect.origin != .zero { return rect }
        }
        return NSRect(origin: NSEvent.mouseLocation, size: .zero)
    }

    /// 組字區有內容時的編輯鍵。
    private func handleEditingKey(_ keyCode: UInt16, client: IMKTextInput) -> Bool {
        switch keyCode {
        case KeyCode.enter, KeyCode.keypadEnter:
            commitAll(client)
        case KeyCode.escape:
            composer.clear()
        case KeyCode.delete:
            composer.backspace()
        case KeyCode.left:
            composer.moveLeft()
        case KeyCode.right:
            composer.moveRight()
        case KeyCode.home:
            composer.moveToStart()
        case KeyCode.end:
            composer.moveToEnd()
        case KeyCode.tab:
            composer.acceptSuggestion()
            let overflow = composer.commitOverflow()
            if !overflow.isEmpty { insert(overflow, client: client) }
        case KeyCode.down:
            showCandidates(client)
            return true
        case KeyCode.up, KeyCode.forwardDelete, KeyCode.pageUp, KeyCode.pageDown:
            break
        default:
            return false
        }
        updateMarkedText(client)
        return true
    }

    // MARK: - 組字區

    private func updateMarkedText(_ client: IMKTextInput) {
        let notFound = NSRange(location: NSNotFound, length: NSNotFound)
        let (text, cursor) = composer.display
        let range = NSRange(location: 0, length: text.utf16.count)
        let attributes = mark(forStyle: kTSMHiliteConvertedText, at: range) as? [NSAttributedString.Key: Any] ?? [:]
        let attributed = NSAttributedString(string: text, attributes: attributes)
        client.setMarkedText(attributed, selectionRange: NSRange(location: cursor, length: 0), replacementRange: notFound)
        updateSuggestion(client)
    }

    private func commitAll(_ client: IMKTextInput?) {
        SuggestionBubble.shared.hide()
        guard let client, !composer.isEmpty else { return }
        insert(composer.commitAll(), client: client)
    }

    private func insert(_ text: String, client: IMKTextInput) {
        client.insertText(text, replacementRange: NSRange(location: NSNotFound, length: NSNotFound))
    }

    // MARK: - 推薦氣泡

    private func updateSuggestion(_ client: IMKTextInput) {
        suggestionGeneration += 1
        guard let suggestion = composer.suggestion else {
            SuggestionBubble.shared.hide()
            return
        }
        placeSuggestion(suggestion.completed, client: client)
        // 有些 app 要等畫面重排後才回報新位置，稍後再對一次
        let generation = suggestionGeneration
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.06) { [weak self] in
            guard let self, self.suggestionGeneration == generation, let client = self.client() else { return }
            self.placeSuggestion(suggestion.completed, client: client)
        }
    }

    private func placeSuggestion(_ text: String, client: IMKTextInput) {
        // 組字區開頭的行框最可靠；游標在同一行時再往右移到游標的位置
        var line = NSRect.zero
        client.attributes(forCharacterIndex: 0, lineHeightRectangle: &line)
        let marked = client.markedRange()
        if line.height > 0, marked.location != NSNotFound, marked.length > 0 {
            var actual = NSRange()
            let start = client.firstRect(forCharacterRange: NSRange(location: marked.location, length: 0), actualRange: &actual)
            let caret = client.firstRect(forCharacterRange: NSRange(location: marked.location + marked.length, length: 0), actualRange: &actual)
            if start.height > 0, caret.height > 0, caret.minY == start.minY, caret.minX > start.minX {
                line = line.offsetBy(dx: caret.minX - start.minX, dy: 0)
            }
        }
        guard line.height > 0 else {
            SuggestionBubble.shared.hide()
            return
        }
        SuggestionBubble.shared.show(text, below: line)
    }

    // MARK: - 候選窗

    private func showCandidates(_ client: IMKTextInput) {
        candidateList = composer.candidates()
        guard !candidateList.isEmpty else { return }
        suggestionGeneration += 1
        SuggestionBubble.shared.hide()
        var caret = NSRect.zero
        client.attributes(forCharacterIndex: 0, lineHeightRectangle: &caret)
        CandidatePanel.shared.show(candidateList.map(\.text), below: caret)
    }

    private func hideCandidates() {
        CandidatePanel.shared.hide()
        candidateList = []
    }

    private func selectCandidate(at index: Int, client: IMKTextInput) {
        guard candidateList.indices.contains(index) else { return }
        let candidate = candidateList[index]
        hideCandidates()
        composer.select(candidate)
        updateMarkedText(client)
    }

    /// 候選窗開著時的按鍵；不處理的鍵回傳 false，關掉候選窗後照常處理。
    private func handleCandidateKey(_ event: NSEvent, client: IMKTextInput) -> Bool {
        let panel = CandidatePanel.shared
        switch event.keyCode {
        case KeyCode.escape:
            hideCandidates()
        case KeyCode.up:
            panel.move(-1)
        case KeyCode.down:
            panel.move(1)
        case KeyCode.left, KeyCode.pageUp:
            panel.page(-1)
        case KeyCode.right, KeyCode.pageDown:
            panel.page(1)
        case KeyCode.enter, KeyCode.keypadEnter, KeyCode.space:
            selectCandidate(at: panel.selected, client: client)
        default:
            guard let c = event.characters?.first, let n = c.wholeNumberValue, c.isASCII,
                  let index = panel.index(forNumber: n) else { return false }
            selectCandidate(at: index, client: client)
        }
        return true
    }
}
