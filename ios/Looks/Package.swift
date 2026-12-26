// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "Looks",
    platforms: [.iOS("27.0"), .macOS(.v26)],
    products: [.library(name: "Looks", targets: ["Looks"])],
    targets: [
        .target(name: "Looks", resources: [.process("Glyphs.xcassets"), .process("Previews.xcassets"), .copy("NOTICE.md")]),
        // only for the Mac: photographs looks, for the eye and for the tests
        .target(name: "LooksStudio", dependencies: ["Looks"]),
        .executableTarget(name: "LooksShots", dependencies: ["Looks", "LooksStudio"]),
        .executableTarget(name: "VaultShots", dependencies: ["Looks", "LooksStudio"]),
        .testTarget(name: "LooksTests", dependencies: ["Looks", "LooksStudio"]),
    ]
)
