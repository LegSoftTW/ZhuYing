import Cocoa

/// 蓋在文字上的透明小視窗：不搶焦點、不接滑鼠。
private func makeOverlayPanel(shadow: Bool) -> NSPanel {
    let panel = NSPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
    panel.level = .popUpMenu
    panel.isOpaque = false
    panel.backgroundColor = .clear
    panel.hasShadow = shadow
    panel.ignoresMouseEvents = true
    panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
    return panel
}

/// 游標下方的推薦小氣泡：顯示補完後的整個詞，按 Tab 接受。
final class SuggestionBubble {
    static let shared = SuggestionBubble()

    private let panel = makeOverlayPanel(shadow: true)
    private let label = NSTextField(labelWithString: "")
    private static let padding = NSSize(width: 9, height: 5)
    private static let gap: CGFloat = 5

    private init() {
        let background = NSVisualEffectView()
        background.material = .popover
        background.state = .active
        background.wantsLayer = true
        background.layer?.cornerRadius = 7
        background.layer?.masksToBounds = true
        label.lineBreakMode = .byClipping
        background.addSubview(label)
        panel.contentView = background
    }

    /// `caret`：游標所在的行框（螢幕座標）；氣泡貼在它下方，放不下就改到上方。
    func show(_ text: String, below caret: NSRect) {
        let content = NSMutableAttributedString(string: text, attributes: [
            .font: NSFont.systemFont(ofSize: 14), .foregroundColor: NSColor.labelColor,
        ])
        content.append(NSAttributedString(string: "  ⇥", attributes: [
            .font: NSFont.systemFont(ofSize: 12), .foregroundColor: NSColor.tertiaryLabelColor,
        ]))
        label.attributedStringValue = content

        let pad = Self.padding
        let text = label.fittingSize
        let size = NSSize(width: ceil(text.width) + pad.width * 2, height: ceil(text.height) + pad.height * 2)
        label.frame = NSRect(x: pad.width, y: pad.height, width: ceil(text.width), height: ceil(text.height))

        var origin = NSPoint(x: caret.minX - pad.width, y: caret.minY - Self.gap - size.height)
        if let visible = (NSScreen.screens.first { $0.frame.contains(caret.origin) } ?? NSScreen.main)?.visibleFrame {
            if origin.y < visible.minY { origin.y = caret.maxY + Self.gap }
            origin.x = min(max(origin.x, visible.minX), visible.maxX - size.width)
        }
        panel.setFrame(NSRect(origin: origin, size: size), display: true)
        panel.orderFront(nil)
    }

    func hide() {
        panel.orderOut(nil)
    }
}

/// 切換英數模式時，在游標旁短暫顯示目前模式。
final class ModeBadge {
    static let shared = ModeBadge()

    private let panel = makeOverlayPanel(shadow: true)
    private let label = NSTextField(labelWithString: "")
    private var generation = 0
    private static let side: CGFloat = 30

    private init() {
        let background = NSVisualEffectView()
        background.material = .hudWindow
        background.state = .active
        background.wantsLayer = true
        background.layer?.cornerRadius = 8
        background.layer?.masksToBounds = true
        label.font = .systemFont(ofSize: 15, weight: .medium)
        label.textColor = .labelColor
        label.alignment = .center
        background.addSubview(label)
        panel.contentView = background
        panel.setContentSize(NSSize(width: Self.side, height: Self.side))
    }

    func show(_ text: String, near caret: NSRect) {
        label.stringValue = text
        let size = label.fittingSize
        label.frame = NSRect(x: 0, y: (Self.side - size.height) / 2, width: Self.side, height: size.height)
        var origin = NSPoint(x: caret.minX, y: caret.minY - Self.side - 6)
        if let visible = (NSScreen.screens.first { $0.frame.contains(caret.origin) } ?? NSScreen.main)?.visibleFrame {
            if origin.y < visible.minY { origin.y = caret.maxY + 6 }
            origin.x = min(max(origin.x, visible.minX), visible.maxX - Self.side)
        }
        panel.setFrameOrigin(origin)
        panel.alphaValue = 1
        panel.orderFront(nil)

        generation += 1
        let current = generation
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.8) { [weak self] in
            guard let self, self.generation == current else { return }
            NSAnimationContext.runAnimationGroup({ context in
                context.duration = 0.2
                self.panel.animator().alphaValue = 0
            }, completionHandler: {
                if self.generation == current { self.panel.orderOut(nil) }
            })
        }
    }
}
