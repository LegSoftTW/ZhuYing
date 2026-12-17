// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "ZhuYingCore",
    platforms: [.macOS(.v14)],
    products: [.library(name: "ZhuYingCore", targets: ["ZhuYingCore"])],
    targets: [
        .target(name: "ZhuYingCore", resources: [.copy("Resources")]),
        .testTarget(name: "ZhuYingCoreTests", dependencies: ["ZhuYingCore"]),
    ],
    swiftLanguageModes: [.v5]
)
