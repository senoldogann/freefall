import LooksStudio
import SwiftUI
import Testing

@testable import Looks

@MainActor
@Suite("Text can be read on the backdrop that is really behind it")
struct BackdropTests {
    /// The colours of a palette are only a promise; this looks at the pixels under the words and the list, with everything that the look draws
    /// around its stage.
    @Test(arguments: Look.all, Phase.allCases)
    func text(look: Look, phase: Phase) throws {
        let camera = try Moments.camera.get()
        let parts = try Moments.parts(look, phase, .large)
        let bar = try #require(parts[.controls]?.first)
        for variant in Variant.all(of: look) {
            let pixels = try #require(Pixels(try backdrop(of: look, phase, variant, camera), scale: 1))
            for part in [HomePart.words, .ideas] {
                // the words have the strong colour only for what is going on, not for what came of it
                let roles: [KeyPath<Palette, Swatch>] = part == .ideas || phase.isBusy ? [\.ink, \.soft, \.signalText] : [\.ink, \.soft]
                for frame in parts[part] ?? [] {
                    let samples = pixels.samples(in: seen(frame, above: bar), every: 6)
                    for role in roles {
                        let shade = look.palette[keyPath: role].shade(variant.scheme, variant.contrast)
                        let worst = samples.map { Contrast.ratio(shade, on: $0) }.min() ?? 21
                        // in the list this colour only repeats what a warning sign says already
                        let least = part == .ideas && role == \.signalText ? 3 : 4.5
                        #expect(worst >= least, "\(role) in \(part), \(variant), is \(worst.formatted(.number.precision(.fractionLength(2)))) to 1, needs \(least)")
                    }
                }
            }
        }
    }

    /// A long answer has the strong colour in it, for what unfolds it and for its numbers, and unfolded it lies where the stage was before.
    @Test("a long answer can be read, folded and unfolded, and so can the keys below it", arguments: Look.all)
    func answers(look: Look) throws {
        let camera = try Moments.camera.get(), state = Samples.answers[0].state, short = Samples.home(.landed), taste = Taste(look: look.id, family: nil, size: .system)
        try Fonts.register()
        for (name, home, parts) in [
            ("short", HomeScreen(state: short, level: { 0 }, actions: .none), Survey.parts(of: short, wearing: taste, at: .large, on: .large)),
            ("folded", HomeScreen(state: state, level: { 0 }, actions: .none), Survey.parts(of: state, wearing: taste, at: .large, on: .large)),
            ("unfolded", HomeScreen(unfolded: state), Survey.parts(ofUnfolded: state, wearing: taste, at: .large, on: .large)),
        ] {
            let words = try #require(parts[.words]?.first), bar = try #require(parts[.controls]?.first)
            let seen = words.intersection(CGRect(x: 0, y: 0, width: Model.large.size.width, height: bar.minY))
            // the poster has its keys on a black bar, whose colours are tried on their own
            let keys = look == .poster ? [] : (parts[.answerKeys] ?? []).map { $0.insetBy(dx: 20, dy: 12) }
            for variant in Variant.all(of: look) {
                let isBareHome = look == .altimeter || !Look.classics.contains(look)
                let view = isBareHome
                    ? AnyView(Phone(.large) { home.wearing(taste) }.environment(\.isBare, true).environment(\.frozenTime, Samples.time))
                    : AnyView(look.drawing.anyBackdrop(state.flight).wearing(taste))
                let pixels = try #require(Pixels(try camera.photograph(view.environment(\._colorSchemeContrast, variant.contrast), size: Model.large.size, scale: 1, isDark: variant.scheme == .dark), scale: 1))
                for (place, roles) in [(seen, name == "short" ? [\Palette.ink, \.soft] : [\Palette.ink, \.soft, \.signalText])] + keys.map({ ($0, [\Palette.signalText]) }) {
                    let samples = pixels.samples(in: place, every: 6)
                    for role in roles {
                        let shade = look.palette[keyPath: role].shade(variant.scheme, variant.contrast)
                        let worst = samples.map { Contrast.ratio(shade, on: $0) }.min() ?? 21
                        #expect(worst >= 4.5, "\(role) \(name) at \(place), \(variant), is \(worst.formatted(.number.precision(.fractionLength(2)))) to 1")
                    }
                }
            }
        }
    }

    private func backdrop(of look: Look, _ phase: Phase, _ variant: Variant, _ camera: Camera) throws -> CGImage {
        let taste = Taste(look: look.id, family: nil, size: .system)
        // the first six draw nothing beyond their stage that is not in the backdrop
        guard !Look.classics.contains(look) else {
            let view = look.drawing.anyBackdrop(Samples.flight(phase)).wearing(taste).environment(\._colorSchemeContrast, variant.contrast)
            return try camera.photograph(view, size: Model.large.size, scale: 1, isDark: variant.scheme == .dark)
        }
        let view = Phone(.large) { HomeScreen(state: Moments.state(phase), level: { Samples.level }, actions: .none).wearing(taste) }
            .environment(\.isBare, true)
            .environment(\.frozenTime, Samples.time)
            .environment(\._colorSchemeContrast, variant.contrast)
        return try camera.photograph(view, size: Model.large.size, scale: 1, isDark: variant.scheme == .dark)
    }

    /// Without what lies under the bar at the bottom, and the strip above it where a list may fade out.
    private func seen(_ frame: CGRect, above bar: CGRect) -> CGRect {
        bar.minY > frame.maxY ? frame : frame.intersection(CGRect(x: 0, y: 0, width: Model.large.size.width, height: bar.minY - 56))
    }
}
