import LooksStudio
import SwiftUI
import Testing

@testable import Looks

@MainActor
@Suite("Text can be read on the backdrop that is really behind it")
struct BackdropTests {
    /// The colours of a palette are only a promise; this looks at the pixels under the words and the list.
    @Test(arguments: Look.all, Phase.allCases)
    func text(look: Look, phase: Phase) throws {
        let camera = try Moments.camera.get()
        let parts = try Moments.parts(look, phase, .large)
        let bar = try #require(parts[.controls]?.first)
        for variant in Variant.all(of: look) {
            let pixels = try #require(Pixels(try backdrop(of: look, phase, variant, camera), scale: 1))
            for part in [HomePart.words, .past] {
                // the words have the strong colour only for what is going on, not for what came of it
                let roles: [KeyPath<Palette, Swatch>] = part == .past || phase.isBusy ? [\.ink, \.soft, \.signalText] : [\.ink, \.soft]
                for frame in parts[part] ?? [] {
                    for role in roles {
                        let shade = look.palette[keyPath: role].shade(variant.scheme, variant.contrast)
                        let worst = pixels.samples(in: seen(frame, above: bar), every: 6).map { Contrast.ratio(shade, on: $0) }.min() ?? 21
                        // in the list this colour only repeats what a warning sign says already
                        let least = part == .past && role == \.signalText ? 3 : 4.5
                        #expect(worst >= least, "\(role) in \(part), \(variant), is \(worst.formatted(.number.precision(.fractionLength(2)))) to 1, needs \(least)")
                    }
                }
            }
        }
    }

    private func backdrop(of look: Look, _ phase: Phase, _ variant: Variant, _ camera: Camera) throws -> CGImage {
        let flight = Samples.flight(phase).with { $0.time = Samples.time; $0.level = phase == .listening ? Samples.level : 0 }
        let view = look.drawing.anyBackdrop(flight)
            .wearing(Taste(look: look.id, family: nil, size: .system))
            .environment(\._colorSchemeContrast, variant.contrast)
        return try camera.photograph(view, size: Phone<EmptyView>.size, scale: 1, isDark: variant.scheme == .dark)
    }

    /// Without what lies under the bar at the bottom, and the strip above it where a list may fade out.
    private func seen(_ frame: CGRect, above bar: CGRect) -> CGRect {
        bar.minY > frame.maxY ? frame : frame.intersection(CGRect(x: 0, y: 0, width: Phone<EmptyView>.size.width, height: bar.minY - 56))
    }
}
