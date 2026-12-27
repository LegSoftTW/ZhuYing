import Cocoa

/// 候選字視窗：直式清單、1–9 編號，深淺色跟隨系統。選到哪一個、翻到哪一頁由判斷核心決定。
final class CandidatePanel {
    static let shared = CandidatePanel()

    private let panel: NSPanel
    private let listView = CandidateListView()
    private weak var controller: InputController?

    private init() {
        panel = NSPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        panel.level = .popUpMenu
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]

        let background = NSVisualEffectView()
        background.material = .popover
        background.state = .active
        background.wantsLayer = true
        background.layer?.cornerRadius = 10
        background.layer?.masksToBounds = true
        background.addSubview(listView)
        panel.contentView = background

        listView.onPick = { [weak self] in self?.controller?.pickCandidate($0) }
        listView.onTurnPage = { [weak self] in self?.controller?.turnCandidatePage($0) }
    }

    /// 顯示這一頁；已經開著就留在原位，只換內容。
    func show(_ items: [String], selected: Int, pageLabel: String?, below caret: NSRect, for controller: InputController) {
        self.controller = controller
        listView.configure(items: items, selected: selected, pageLabel: pageLabel)
        let size = listView.fittingSize
        let origin = panel.frame.origin
        let top = panel.frame.maxY
        panel.setContentSize(size)
        listView.frame = NSRect(origin: .zero, size: size)
        if panel.isVisible {
            panel.setFrameOrigin(NSPoint(x: origin.x, y: top - size.height))
        } else {
            place(below: caret)
            panel.orderFront(nil)
        }
    }

    func hide() {
        panel.orderOut(nil)
        listView.resetPointer()
    }

    private func place(below caret: NSRect) {
        let size = panel.frame.size
        let screen = NSScreen.screens.first { $0.frame.contains(caret.origin) } ?? NSScreen.main
        let visible = screen?.visibleFrame ?? .zero
        var x = caret.minX - CandidateListView.inset
        var y = caret.minY - 6 - size.height
        if y < visible.minY { y = caret.maxY + 6 }
        x = min(max(x, visible.minX), visible.maxX - size.width)
        panel.setFrameOrigin(NSPoint(x: x, y: y))
    }
}

private final class CandidateListView: NSView {
    static let inset: CGFloat = 6
    private let rowHeight: CGFloat = 30
    private let font = NSFont.systemFont(ofSize: 17)
    private let numberFont = NSFont.monospacedDigitSystemFont(ofSize: 12, weight: .medium)
    private let footerFont = NSFont.systemFont(ofSize: 11)

    private var items: [String] = []
    private var selected = 0
    private var pageLabel: String?

    var onPick: ((Int) -> Void)?
    var onTurnPage: ((Int) -> Void)?
    /// 滑鼠移到的那一列；候選窗剛好開在滑鼠下面、滑鼠沒動時不算。
    private var hovered: Int?
    private var scrolled: CGFloat = 0

    override var isFlipped: Bool { true }

    func configure(items: [String], selected: Int, pageLabel: String?) {
        self.items = items
        self.selected = selected
        self.pageLabel = pageLabel
        needsDisplay = true
    }

    override var fittingSize: NSSize {
        let textWidth = items.map { ($0 as NSString).size(withAttributes: [.font: font]).width }.max() ?? 0
        let width = max(Self.inset * 2 + 26 + textWidth + 14, 96)
        let footer: CGFloat = pageLabel == nil ? 0 : 20
        return NSSize(width: ceil(width), height: Self.inset * 2 + rowHeight * CGFloat(items.count) + footer)
    }

    // MARK: - 滑鼠

    func resetPointer() {
        hovered = nil
        scrolled = 0
    }

    private func row(at event: NSEvent) -> Int? {
        let point = convert(event.locationInWindow, from: nil)
        guard bounds.contains(point), point.y >= Self.inset else { return nil }
        let index = Int((point.y - Self.inset) / rowHeight)
        return items.indices.contains(index) ? index : nil
    }

    private func hover(_ row: Int?) {
        guard hovered != row else { return }
        hovered = row
        needsDisplay = true
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        trackingAreas.forEach(removeTrackingArea)
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeAlways, .inVisibleRect], owner: self))
    }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func mouseMoved(with event: NSEvent) { hover(row(at: event)) }

    override func mouseDragged(with event: NSEvent) { hover(row(at: event)) }

    override func mouseExited(with event: NSEvent) { hover(nil) }

    override func mouseDown(with event: NSEvent) { hover(row(at: event)) }

    override func mouseUp(with event: NSEvent) {
        if let row = row(at: event) { onPick?(row) }
    }

    override func scrollWheel(with event: NSEvent) {
        // 手指離開後的慣性不算，免得一次翻過好幾頁
        guard event.momentumPhase.isEmpty else { return }
        if event.phase == .began { scrolled = 0 }
        scrolled += event.scrollingDeltaY
        let step: CGFloat = event.hasPreciseScrollingDeltas ? 40 : 1
        guard abs(scrolled) >= step else { return }
        onTurnPage?(scrolled < 0 ? 1 : -1)
        scrolled = 0
    }

    override func draw(_ dirtyRect: NSRect) {
        for (i, item) in items.enumerated() {
            let row = NSRect(x: Self.inset, y: Self.inset + rowHeight * CGFloat(i),
                             width: bounds.width - Self.inset * 2, height: rowHeight)
            let isSelected = i == selected
            if isSelected {
                NSColor.controlAccentColor.setFill()
                NSBezierPath(roundedRect: row, xRadius: 6, yRadius: 6).fill()
            } else if i == hovered {
                NSColor.labelColor.withAlphaComponent(0.08).setFill()
                NSBezierPath(roundedRect: row, xRadius: 6, yRadius: 6).fill()
            }
            let numberColor = isSelected ? NSColor.white.withAlphaComponent(0.8) : NSColor.labelColor.withAlphaComponent(0.4)
            let textColor = isSelected ? NSColor.white : NSColor.labelColor
            draw("\(i + 1)", font: numberFont, color: numberColor, x: row.minX + 9, in: row)
            draw(item, font: font, color: textColor, x: row.minX + 26, in: row)
        }
        if let pageLabel {
            let y = Self.inset + rowHeight * CGFloat(items.count)
            let attrs: [NSAttributedString.Key: Any] = [.font: footerFont, .foregroundColor: NSColor.labelColor.withAlphaComponent(0.35)]
            let size = (pageLabel as NSString).size(withAttributes: attrs)
            (pageLabel as NSString).draw(at: NSPoint(x: bounds.width - Self.inset - 8 - size.width, y: y + (20 - size.height) / 2), withAttributes: attrs)
        }
    }

    private func draw(_ text: String, font: NSFont, color: NSColor, x: CGFloat, in row: NSRect) {
        let attrs: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: color]
        let size = (text as NSString).size(withAttributes: attrs)
        (text as NSString).draw(at: NSPoint(x: x, y: row.midY - size.height / 2), withAttributes: attrs)
    }
}
