// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "Reflex",
    platforms: [.iOS("27.0"), .macOS(.v26)],
    products: [.library(name: "Reflex", targets: ["Reflex"])],
    targets: [
        // The phone runs a debug build, and without this comparing a name with all contacts takes some thirty to forty times as long.
        // SwiftPM has no other setting for it, and takes unsafeFlags only from a package that is used by its path, as the app does.
        .target(name: "Reflex", swiftSettings: [.unsafeFlags(["-O"], .when(configuration: .debug))]),
        .testTarget(name: "ReflexTests", dependencies: ["Reflex"], resources: [.process("Resources")]),
    ]
)
