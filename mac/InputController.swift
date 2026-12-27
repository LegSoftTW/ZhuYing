import Cocoa
import InputMethodKit

/// InputMethodKit 外殼：把按鍵轉交給判斷核心，再照它回傳的結果更新組字區與視窗。
@objc(ZhuYingInputController)
final class InputController: IMKInputController {
    private let session = zy_session_new(Core.engine)!
    private var suggestionGeneration = 0

    private static let pointerMonitor: Any? = NSEvent.addGlobalMonitorForEvents(
        matching: [.leftMouseDown, .rightMouseDown, .otherMouseDown, .scrollWheel]) { _ in
        zy_engine_cancel_shift(Core.engine)
        SuggestionBubble.shared.hide()
    }

    private enum KeyCode {
        static let leftShift: UInt16 = 56, rightShift: UInt16 = 60
        /// 不輸出字元的鍵。
        static let special: [UInt16: Int] = [
            36: ZY_KEY_ENTER, 76: ZY_KEY_ENTER, 48: ZY_KEY_TAB, 51: ZY_KEY_BACKSPACE, 117: ZY_KEY_DELETE,
            53: ZY_KEY_ESCAPE, 123: ZY_KEY_LEFT, 124: ZY_KEY_RIGHT, 125: ZY_KEY_DOWN, 126: ZY_KEY_UP,
            115: ZY_KEY_HOME, 119: ZY_KEY_END, 116: ZY_KEY_PAGE_UP, 121: ZY_KEY_PAGE_DOWN,
        ]
        /// 數字鍵盤上會輸出字元的鍵：0–9 . * + - / = 與 Clear（不含 Enter）。
        static let keypad: Set<UInt16> = [65, 67, 69, 71, 75, 78, 81, 82, 83, 84, 85, 86, 87, 88, 89, 91, 92]
    }

    deinit {
        zy_session_free(session)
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
        zy_engine_reset_english_only(Core.engine)
    }

    @objc private func clearMemory(_ sender: Any?) {
        NSApp.activate()
        let alert = NSAlert()
        alert.messageText = "清除學習記錄？"
        alert.informativeText = "選過的字與中英判斷會全部清掉，無法復原。"
        alert.addButton(withTitle: "清除").hasDestructiveAction = true
        alert.addButton(withTitle: "取消")
        if alert.runModal() == .alertFirstButtonReturn {
            zy_engine_clear_memory(Core.engine)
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
        let client = sender as? IMKTextInput
        client?.overrideKeyboard(withKeyboardNamed: "com.apple.keylayout.ABC")
        guard let badge = zy_session_activate(session, client?.bundleIdentifier() ?? "")?.pointee.badge.map({ String(cString: $0) }) else { return }
        // 剛切過來時 app 還不知道游標在哪裡，稍後再問
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { [weak self] in
            guard let self, let client = self.client() else { return }
            ModeBadge.shared.show(badge, near: self.caretRect(client))
        }
    }

    override func deactivateServer(_ sender: Any!) {
        zy_engine_cancel_shift(Core.engine)
        commitAll(sender as? IMKTextInput)
    }

    override func commitComposition(_ sender: Any!) {
        commitAll(sender as? IMKTextInput)
    }

    private func commitAll(_ client: IMKTextInput?) {
        guard let client else {
            CandidatePanel.shared.hide()
            SuggestionBubble.shared.hide()
            return
        }
        apply(zy_session_commit(session).pointee, client: client)
    }

    // MARK: - 按鍵

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event, let client = sender as? IMKTextInput else { return false }
        zy_session_set_options(session, Settings.suggestions, Settings.shiftTogglesEnglish)
        if event.type == .flagsChanged {
            handleModifiers(event, client: client)
            return false
        }
        guard event.type == .keyDown else { return false }

        var code = ZY_KEY_OTHER
        var character: UInt32 = 0
        if let special = KeyCode.special[event.keyCode] {
            code = special
        } else if let scalars = event.characters?.unicodeScalars, scalars.count == 1, let scalar = scalars.first {
            code = ZY_KEY_CHAR
            character = scalar.value
        }
        let modifiers = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        var flags = 0
        if modifiers.contains(.shift) { flags |= ZY_FLAG_SHIFT }
        if !modifiers.isDisjoint(with: [.command, .control, .option]) { flags |= ZY_FLAG_MODIFIER }
        if modifiers.contains(.capsLock) { flags |= ZY_FLAG_CAPS_LOCK }
        if KeyCode.keypad.contains(event.keyCode) { flags |= ZY_FLAG_KEYPAD }

        let update = zy_session_key(session, UInt32(code), character, UInt32(flags)).pointee
        apply(update, client: client)
        return update.handled
    }

    /// 單獨短按一下 Shift（中間沒按其他鍵、沒點滑鼠）就切換英數模式。
    private func handleModifiers(_ event: NSEvent, client: IMKTextInput) {
        let flags = event.modifierFlags.intersection([.shift, .control, .option, .command])
        let isShift = event.keyCode == KeyCode.leftShift || event.keyCode == KeyCode.rightShift
        if isShift, flags == .shift {
            zy_session_shift_down(session, event.timestamp)
        } else if isShift, flags.isEmpty {
            if let update = zy_session_shift_up(session, event.timestamp) {
                apply(update.pointee, client: client)
            }
        } else {
            zy_engine_cancel_shift(Core.engine)
        }
    }

    // MARK: - 用滑鼠選字

    func pickCandidate(_ index: Int) {
        zy_engine_cancel_shift(Core.engine)
        guard let client = client(), let update = zy_session_pick(session, UInt32(index)) else { return }
        apply(update.pointee, client: client)
    }

    func turnCandidatePage(_ delta: Int) {
        guard let client = client(), let update = zy_session_page(session, Int32(delta)) else { return }
        apply(update.pointee, client: client)
    }

    /// 照核心回傳的結果更新文件與視窗。
    private func apply(_ update: ZYUpdate, client: IMKTextInput) {
        let notFound = NSRange(location: NSNotFound, length: NSNotFound)
        let commit = String(cString: update.commit)
        if !commit.isEmpty {
            client.insertText(commit, replacementRange: notFound)
        }
        if update.has_marked {
            let text = String(cString: update.marked)
            let range = NSRange(location: 0, length: text.utf16.count)
            let attributes = mark(forStyle: kTSMHiliteConvertedText, at: range) as? [NSAttributedString.Key: Any] ?? [:]
            client.setMarkedText(NSAttributedString(string: text, attributes: attributes),
                                 selectionRange: NSRange(location: Int(update.cursor), length: 0), replacementRange: notFound)
        }

        if update.candidate_count > 0, let candidates = update.candidates {
            let items = (0..<Int(update.candidate_count)).map { String(cString: candidates[$0]!) }
            let pageLabel = update.pages > 1 ? "\(update.page + 1)/\(update.pages)" : nil
            CandidatePanel.shared.show(items, selected: Int(update.selected), pageLabel: pageLabel, below: lineRect(client), for: self)
        } else {
            CandidatePanel.shared.hide()
        }

        suggestionGeneration += 1
        if let suggestion = update.suggestion.map({ String(cString: $0) }) {
            placeSuggestion(suggestion, client: client)
            // 有些 app 要等畫面重排後才回報新位置，稍後再對一次
            let generation = suggestionGeneration
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.06) { [weak self] in
                guard let self, self.suggestionGeneration == generation, let client = self.client() else { return }
                self.placeSuggestion(suggestion, client: client)
            }
        } else {
            SuggestionBubble.shared.hide()
        }

        if let badge = update.badge {
            ModeBadge.shared.show(String(cString: badge), near: caretRect(client))
        }
    }

    // MARK: - 位置

    /// 組字區開頭的行框（螢幕座標）。
    private func lineRect(_ client: IMKTextInput) -> NSRect {
        var rect = NSRect.zero
        client.attributes(forCharacterIndex: 0, lineHeightRectangle: &rect)
        return rect
    }

    /// 沒有組字區時的游標位置；app 不回報就用滑鼠位置。
    private func caretRect(_ client: IMKTextInput) -> NSRect {
        var rect = lineRect(client)
        if rect.height > 0, rect.origin != .zero { return rect }
        let selection = client.selectedRange()
        if selection.location != NSNotFound {
            var actual = NSRange()
            rect = client.firstRect(forCharacterRange: NSRange(location: selection.location, length: 0), actualRange: &actual)
            if rect.height > 0, rect.origin != .zero { return rect }
        }
        return NSRect(origin: NSEvent.mouseLocation, size: .zero)
    }

    private func placeSuggestion(_ text: String, client: IMKTextInput) {
        // 組字區開頭的行框最可靠；游標在同一行時再往右移到游標的位置
        var line = lineRect(client)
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
}
