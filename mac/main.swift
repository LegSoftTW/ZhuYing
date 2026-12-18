import Carbon
import Cocoa
import InputMethodKit

enum Core {
    /// 判斷核心：詞庫檔直接對映進來，第一次用到時開啟。
    static let engine: OpaquePointer = {
        let memory = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("ZhuYing/user.json")
        guard let data = Bundle.main.url(forResource: "zhuying", withExtension: "dat"),
              let engine = zy_engine_open(data.path, memory.path) else {
            fatalError("無法載入詞庫")
        }
        return engine
    }()
}

/// `ZhuYing install`：向系統註冊並啟用輸入法。新版 macOS 不讓程式自行啟用時，打開鍵盤設定讓使用者加入。
if CommandLine.arguments.dropFirst().first == "install" {
    TISRegisterInputSource(Bundle.main.bundleURL as CFURL)
    let filter = [kTISPropertyBundleID as String: Bundle.main.bundleIdentifier!] as CFDictionary
    let sources = TISCreateInputSourceList(filter, true)?.takeRetainedValue() as? [TISInputSource] ?? []
    for source in sources {
        TISEnableInputSource(source)
        TISSelectInputSource(source)
    }
    let current = TISCreateInputSourceList(filter, false)?.takeRetainedValue() as? [TISInputSource] ?? []
    let enabled = current.contains { source in
        guard let value = TISGetInputSourceProperty(source, kTISPropertyInputSourceIsEnabled) else { return false }
        return CFBooleanGetValue(Unmanaged<CFBoolean>.fromOpaque(value).takeUnretainedValue())
    }
    if !sources.isEmpty && !enabled {
        NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.Keyboard-Settings.extension")!)
    }
    exit(sources.isEmpty ? 1 : 0)
}

let name = Bundle.main.infoDictionary?["InputMethodConnectionName"] as! String
guard let server = IMKServer(name: name, bundleIdentifier: Bundle.main.bundleIdentifier) else {
    fatalError("無法建立 IMKServer")
}
_ = server
Updater.shared.start()
NSApplication.shared.run()
