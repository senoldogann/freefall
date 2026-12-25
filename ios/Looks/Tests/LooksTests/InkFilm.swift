import AppKit
import ImageIO
import LooksStudio
import Observation
import SwiftUI
import Testing
import UniformTypeIdentifiers

@testable import Looks

@MainActor @Observable
final class InkScene {
    var state = Samples.home(.idle)
    var level = 0.0
}

struct InkSet: View {
    let scene: InkScene
    var body: some View {
        HomeScreen(state: scene.state, level: { scene.level }, actions: .none).wearing(Taste(look: "ink", family: nil, size: .system))
            .safeAreaPadding(.top, 62).safeAreaPadding(.bottom, 34).frame(width: 440, height: 956)
            .environment(\.locale, Locale(identifier: "tr_TR"))
    }
}

@MainActor
@Suite("ink film", .serialized)
struct InkFilm {
    @Test func film() async throws {
        try Fonts.register()
        await InkStudio.open()
        let scene = InkScene()
        let host = NSHostingView(rootView: InkSet(scene: scene))
        host.frame = CGRect(x: 0, y: 0, width: 440, height: 956)
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        func frame() throws -> CGImage {
            host.layoutSubtreeIfNeeded()
            let picture = try #require(host.bitmapImageRepForCachingDisplay(in: host.bounds))
            host.cacheDisplay(in: host.bounds, to: picture)
            return try #require(picture.cgImage)
        }
        func moment(_ phase: Phase, _ altitude: Double) -> HomeState {
            var state = Samples.home(phase)
            state.flight.altitude = altitude
            state.notices = []
            return state
        }
        let takes: [(String, HomeState, HomeState, Double)] = [
            ("a-idle-listening", moment(.idle, 0), moment(.listening, 1), 0.7),
            ("b-listening-working", moment(.listening, 1), moment(.working, 0.92), 0),
            ("c-working-asking", moment(.working, 0.43), moment(.asking, 0.43), 0),
            ("d-working-landed", moment(.working, 0.2), moment(.landed, 0), 0),
            ("e-working-failed", moment(.working, 0.5), moment(.failed, 0.5), 0),
        ]
        for (name, before, after, level) in takes {
            scene.level = 0
            scene.state = before
            // long enough for every spring to come to rest
            for _ in 0..<70 { _ = try frame(); try await Task.sleep(for: .milliseconds(50)) }
            var strip: [CGImage] = [try frame()]
            let clock = ContinuousClock(), start = clock.now
            scene.state = after
            for time in [0.08, 0.2, 0.4, 0.7, 1.1, 1.8, 3.0] {
                while clock.now - start < .seconds(time) {
                    scene.level = level * (0.6 + 0.4 * sin(Double((clock.now - start).components.attoseconds) / 1e18 * 9))
                    _ = try frame()
                    try await Task.sleep(for: .milliseconds(12))
                }
                strip.append(try frame())
            }
            let width = 300, height = 652
            let sheet = try #require(CGContext(data: nil, width: strip.count * (width + 8), height: height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
            sheet.interpolationQuality = .high
            for (index, image) in strip.enumerated() { sheet.draw(image, in: CGRect(x: index * (width + 8), y: 0, width: width, height: height)) }
            let target = try #require(CGImageDestinationCreateWithURL(URL(filePath: "/Users/dogan/Library/Caches/freefall/looks-work/ink/sketch/film-\(name).png") as CFURL, UTType.png.identifier as CFString, 1, nil))
            CGImageDestinationAddImage(target, try #require(sheet.makeImage()), nil)
            #expect(CGImageDestinationFinalize(target))
        }
    }
}
