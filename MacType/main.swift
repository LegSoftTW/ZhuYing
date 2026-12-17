import Carbon
import Cocoa
import InputMethodKit
import MacTypeCore

enum Shared {
    static let engine: Engine = {
        do {
            return try Engine.load(memoryURL: UserMemory.defaultURL)
        } catch {
            fatalError("無法載入詞庫：\(error)")
        }
    }()
}

/// `MacType install`：向系統註冊並啟用輸入法。
if CommandLine.arguments.dropFirst().first == "install" {
    let url = Bundle.main.bundleURL as CFURL
    TISRegisterInputSource(url)
    let filter = [kTISPropertyBundleID as String: Bundle.main.bundleIdentifier!] as CFDictionary
    let sources = TISCreateInputSourceList(filter, true)?.takeRetainedValue() as? [TISInputSource] ?? []
    for source in sources {
        TISEnableInputSource(source)
        TISSelectInputSource(source)
    }
    exit(sources.isEmpty ? 1 : 0)
}

let name = Bundle.main.infoDictionary?["InputMethodConnectionName"] as! String
guard let server = IMKServer(name: name, bundleIdentifier: Bundle.main.bundleIdentifier) else {
    fatalError("無法建立 IMKServer")
}
_ = server
DispatchQueue.global(qos: .userInitiated).async { _ = Shared.engine }
NSApplication.shared.run()
