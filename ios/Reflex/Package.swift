// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "Reflex",
    platforms: [.iOS("27.0"), .macOS(.v26)],
    products: [.library(name: "Reflex", targets: ["Reflex"])],
    targets: [
        .target(name: "Reflex", resources: [.process("Resources")]),
        .testTarget(name: "ReflexTests", dependencies: ["Reflex"], resources: [.process("Resources")]),
    ]
)
