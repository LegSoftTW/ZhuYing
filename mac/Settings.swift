import Foundation

/// 使用者在輸入法選單裡調整的習慣。
enum Settings {
    private static let defaults: UserDefaults = {
        let defaults = UserDefaults.standard
        defaults.register(defaults: [Key.suggestions: true, Key.shiftTogglesEnglish: true])
        return defaults
    }()

    private enum Key {
        static let suggestions = "suggestions"
        static let shiftTogglesEnglish = "shiftTogglesEnglish"
    }

    /// 組字時顯示灰色推薦詞，按 Tab 補完。
    static var suggestions: Bool {
        get { defaults.bool(forKey: Key.suggestions) }
        set { defaults.set(newValue, forKey: Key.suggestions) }
    }

    /// 短按 Shift 切換英數模式。
    static var shiftTogglesEnglish: Bool {
        get { defaults.bool(forKey: Key.shiftTogglesEnglish) }
        set { defaults.set(newValue, forKey: Key.shiftTogglesEnglish) }
    }
}
