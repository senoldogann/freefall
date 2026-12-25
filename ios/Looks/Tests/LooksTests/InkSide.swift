import ImageIO
import LooksStudio
import SwiftUI
import Testing
import UniformTypeIdentifiers

@testable import Looks

@MainActor
@Suite("ink on its side")
struct InkSide {
    @Test func pictures() throws {
        try Fonts.register()
        let camera = try Camera(), folder = URL(filePath: "/Users/dogan/Library/Caches/freefall/looks-work/ink/sketch")
        for (name, state, size) in [("side-landed", Samples.home(.landed), DynamicTypeSize.large), ("side-asking", Samples.home(.asking), .large), ("side-largest", Samples.home(.asking), .accessibility5), ("side-idle", Samples.home(.idle), .large)] {
            let view = HomeScreen(state: state, level: { 0.5 }, actions: .none).wearing(Taste(look: "ink", family: nil, size: .system))
                .safeAreaPadding(.horizontal, 62).safeAreaPadding(.bottom, 21).frame(width: 956, height: 440)
                .environment(\.locale, Locale(identifier: "tr_TR")).environment(\.frozenTime, 1000.3).dynamicTypeSize(size)
            let image = try camera.photograph(view, size: CGSize(width: 956, height: 440), scale: 1, isDark: false)
            let target = try #require(CGImageDestinationCreateWithURL(folder.appending(path: name + ".png") as CFURL, UTType.png.identifier as CFString, 1, nil))
            CGImageDestinationAddImage(target, image, nil)
            #expect(CGImageDestinationFinalize(target))
        }
    }
}
