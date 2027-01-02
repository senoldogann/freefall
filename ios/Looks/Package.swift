// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "Looks",
    defaultLocalization: "tr",
    platforms: [.iOS("27.0"), .macOS(.v26)],
    products: [.library(name: "Looks", targets: ["Looks"])],
    targets: [
        // The phone runs a debug build, and without this a look works out its pictures several times as slowly, in every frame.
        // SwiftPM has no other setting for it, and takes unsafeFlags only from a package that is used by its path, as the app does.
        .target(
            name: "Looks", resources: [.process("Glyphs.xcassets"), .process("Marks.xcassets"), .process("Previews.xcassets"), .process("Localizable.xcstrings"), .copy("NOTICE.md")],
            swiftSettings: [.unsafeFlags(["-O"], .when(configuration: .debug))]
        ),
        // only for the Mac: photographs looks, for the eye and for the tests
        .target(name: "LooksStudio", dependencies: ["Looks"]),
        .executableTarget(name: "LooksShots", dependencies: ["Looks", "LooksStudio"]),
        .testTarget(name: "LooksTests", dependencies: ["Looks", "LooksStudio"]),
    ]
)
