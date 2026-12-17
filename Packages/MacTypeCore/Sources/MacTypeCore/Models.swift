public enum Language: String, Codable, Sendable {
    case zh, en
}

/// 一次按鍵。`char` 是實際打出的字元（Shift+a 為 "A"、Shift+, 為 "<"）；
/// 用 ` 打出的全形符號也是一個按鍵，`char` 就是該符號。
public struct Key: Equatable, Sendable {
    public let char: Character
    public let shifted: Bool

    public init(_ char: Character, shifted: Bool = false) {
        self.char = char
        self.shifted = shifted
    }

    var isLetter: Bool { char.isASCII && char.isLetter }
    var isSpace: Bool { char == " " }
    var isDigit: Bool { !shifted && char.isASCII && char.isNumber }
    /// 可以出現在英文單字裡的字元。
    var isWordChar: Bool { isLetter || char == "'" || (!shifted && char == "-") }
    /// 按著 Shift 打的非字母符號，依前文決定全形或半形。
    var isShiftedSymbol: Bool { shifted && !isLetter && !isSpace }
}

public struct Segment: Equatable, Sendable {
    public enum Kind: Equatable, Sendable {
        case phrase        // 中文詞
        case bopomofo      // 尚未打聲調的注音
        case word          // 英文字典裡的字
        case unknown       // 字典外的英數字串
        case number
        case punct         // 不帶 Shift 的半形標點
        case shiftedSymbol // 帶 Shift 的符號
        case space
        case pinned        // 使用者從候選窗選定
    }

    public let range: Range<Int>
    public internal(set) var text: String
    public let language: Language?
    public let kind: Kind
    public let reading: String?
    let score: Double

    var isPending: Bool { kind == .bopomofo }
}

public struct Candidate: Equatable, Sendable {
    public let text: String
    public let range: Range<Int>
    public let language: Language
    let reading: String?
}

/// 組字區結尾的補完推薦。
public struct Suggestion: Equatable, Sendable {
    /// 接受後會接在組字區後面的文字。
    public let text: String
    let keys: [Key]
    /// 接受後整個詞固定下來的段落。
    let pin: Segment

    /// 補完後的整個詞。
    public var completed: String { pin.text }
}
