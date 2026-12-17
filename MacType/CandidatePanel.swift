import Cocoa

/// 候選字視窗：直式清單、1–9 編號，深淺色跟隨系統。
final class CandidatePanel {
    static let shared = CandidatePanel()
    static let pageSize = 9

    private let panel: NSPanel
    private let listView = CandidateListView()

    private(set) var items: [String] = []
    private(set) var selected = 0

    var isVisible: Bool { panel.isVisible }
    private var pageStart: Int { selected / Self.pageSize * Self.pageSize }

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
    }

    func show(_ items: [String], below caret: NSRect) {
        self.items = items
        selected = 0
        refresh()
        place(below: caret)
        panel.orderFront(nil)
    }

    func hide() {
        panel.orderOut(nil)
        items = []
    }

    func move(_ delta: Int) {
        guard !items.isEmpty else { return }
        selected = min(max(selected + delta, 0), items.count - 1)
        refresh()
    }

    func page(_ delta: Int) {
        guard !items.isEmpty else { return }
        let start = pageStart + delta * Self.pageSize
        guard start >= 0, start < items.count else { return }
        selected = start
        refresh()
    }

    /// 第 n 個（1 起算）在目前這頁的索引。
    func index(forNumber n: Int) -> Int? {
        let i = pageStart + n - 1
        return n >= 1 && n <= Self.pageSize && i < items.count ? i : nil
    }

    private func refresh() {
        let page = Array(items[pageStart..<min(pageStart + Self.pageSize, items.count)])
        let pageCount = (items.count + Self.pageSize - 1) / Self.pageSize
        listView.configure(items: page, selected: selected - pageStart,
                           pageLabel: pageCount > 1 ? "\(pageStart / Self.pageSize + 1)/\(pageCount)" : nil)
        let size = listView.fittingSize
        let origin = panel.frame.origin
        let top = panel.frame.maxY
        panel.setContentSize(size)
        listView.frame = NSRect(origin: .zero, size: size)
        if panel.isVisible {
            panel.setFrameOrigin(NSPoint(x: origin.x, y: top - size.height))
        }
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

    override func draw(_ dirtyRect: NSRect) {
        for (i, item) in items.enumerated() {
            let row = NSRect(x: Self.inset, y: Self.inset + rowHeight * CGFloat(i),
                             width: bounds.width - Self.inset * 2, height: rowHeight)
            let isSelected = i == selected
            if isSelected {
                NSColor.controlAccentColor.setFill()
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
