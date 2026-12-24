// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "FreefallCore",
    platforms: [.iOS(.v18), .macOS(.v15)],
    products: [.library(name: "FreefallCore", targets: ["FreefallCore"])],
    targets: [
        .target(name: "FreefallCore"),
        .testTarget(name: "FreefallCoreTests", dependencies: ["FreefallCore"]),
    ]
)
