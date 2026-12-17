import Cocoa
import InputMethodKit
import MacTypeCore

@objc(MacTypeInputController)
final class InputController: IMKInputController {
    private lazy var composer = Composer(engine: Shared.engine)
    private var candidateList: [Candidate] = []

    private enum KeyCode {
        static let enter: UInt16 = 36, keypadEnter: UInt16 = 76, tab: UInt16 = 48
        static let delete: UInt16 = 51, forwardDelete: UInt16 = 117, escape: UInt16 = 53
        static let left: UInt16 = 123, right: UInt16 = 124, down: UInt16 = 125, up: UInt16 = 126
        static let home: UInt16 = 115, end: UInt16 = 119, pageUp: UInt16 = 116, pageDown: UInt16 = 121
        static let space: UInt16 = 49
    }

    override func recognizedEvents(_ sender: Any!) -> Int {
        Int(NSEvent.EventTypeMask.keyDown.rawValue)
    }

    override func activateServer(_ sender: Any!) {
        (sender as? IMKTextInput)?.overrideKeyboard(withKeyboardNamed: "com.apple.keylayout.ABC")
    }

    override func deactivateServer(_ sender: Any!) {
        hideCandidates()
        commitAll(sender as? IMKTextInput)
    }

    override func commitComposition(_ sender: Any!) {
        hideCandidates()
        commitAll(sender as? IMKTextInput)
    }

    // MARK: - 按鍵

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event, event.type == .keyDown, let client = sender as? IMKTextInput else { return false }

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

        // 數字鍵盤一律輸出原字元
        if flags.contains(.numericPad) {
            commitAll(client)
            return false
        }

        let shifted = flags.contains(.shift)
        let key = Key(c == " " ? " " : c, shifted: shifted && c != " ")
        guard isComposable(key) else {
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
        if key.char == " ", composer.shouldCommitAfterSpace {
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
        return c == " " || ("a"..."z").contains(c) || ("0"..."9").contains(c) || ",./;-'".contains(c)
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
            composer.toggleLanguage()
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
    }

    private func commitAll(_ client: IMKTextInput?) {
        guard let client, !composer.isEmpty else { return }
        insert(composer.commitAll(), client: client)
    }

    private func insert(_ text: String, client: IMKTextInput) {
        client.insertText(text, replacementRange: NSRange(location: NSNotFound, length: NSNotFound))
    }

    // MARK: - 候選窗

    private func showCandidates(_ client: IMKTextInput) {
        candidateList = composer.candidates()
        guard !candidateList.isEmpty else { return }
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
