import LooksStudio
import SwiftUI
import Testing

@testable import Looks

@MainActor
@Suite("Text can be read on the backdrop that is really behind it")
struct BackdropTests {
    static let camera = Result { try Camera() }

    /// The title, the question and the line about other chats stand right on the backdrop and the aura. Where they stand the page says itself: macOS 27 puts
    /// its bars some points away from where macOS 26 has them, and a place written down here was next to the words (2027-01-02).
    @Test("the words of a new chat can be read over every look's backdrop and aura", arguments: Look.all)
    func newChat(look: Look) throws {
        try Fonts.register()
        let camera = try Self.camera.get()
        let sample = try #require(ChatSamples.all.first { $0.name == "new" })
        for variant in Variant.all(of: look) {
            var places: [CGRect] = []
            let view = Phone(.large) { sample.screen.wearing(Taste(look: look.id, family: nil, size: .system)) }
                .environment(\.isBare, true)
                .environment(\.frozenTime, Samples.time)
                .environment(\._colorSchemeContrast, variant.contrast)
                .overlayPreferenceValue(NewChatAnchors.self) { anchors in
                    GeometryReader { area in
                        let _ = { places = anchors.calm.map { area[$0] } }()
                        Color.clear
                    }
                }
            let pixels = try #require(Pixels(try camera.photograph(view, size: Model.large.size, scale: 1, isDark: variant.scheme == .dark), scale: 1))
            places.sort { $0.minY < $1.minY }
            try #require(places.count == 2)
            let roles: [[KeyPath<Palette, Swatch>]] = [[\.ink], [\.ink, \.soft, \.alerts.warning]]
            for (place, roles) in zip(places, roles) {
                let samples = pixels.samples(in: place, every: 8)
                for role in roles {
                    let shade = look.palette[keyPath: role].shade(variant.scheme, variant.contrast)
                    let worst = samples.map { Contrast.ratio(shade, on: $0) }.min() ?? 21
                    #expect(worst >= 4.5, "\(role) on new chat at \(place), \(variant), is \(worst.formatted(.number.precision(.fractionLength(2)))) to 1")
                }
            }
        }
    }
}
