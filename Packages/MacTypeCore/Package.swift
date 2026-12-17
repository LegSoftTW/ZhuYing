// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "MacTypeCore",
    platforms: [.macOS(.v14)],
    products: [.library(name: "MacTypeCore", targets: ["MacTypeCore"])],
    targets: [
        .target(name: "MacTypeCore", resources: [.copy("Resources")]),
        .testTarget(name: "MacTypeCoreTests", dependencies: ["MacTypeCore"]),
    ],
    swiftLanguageModes: [.v5]
)
