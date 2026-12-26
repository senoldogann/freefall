import LooksStudio
import SwiftUI
import Testing

@testable import Looks

/// Light, dark, and both with Increase Contrast.
enum Variant: CaseIterable {
    case light, dark, lightContrast, darkContrast

    var scheme: ColorScheme { self == .light || self == .lightContrast ? .light : .dark }
    var contrast: ColorSchemeContrast { self == .light || self == .dark ? .standard : .increased }

    /// Those that a look is ever seen in.
    static func all(of look: Look) -> [Variant] { allCases.filter { look.scheme == nil || look.scheme == $0.scheme } }
}

extension Look: CustomTestStringConvertible {
    public var testDescription: String { id.rawValue }
}

/// What Apple asks for: 4.5 to 1 for text up to 17 points, 3 to 1 for larger text and for signs.
private let (forText, forSigns) = (4.5, 3.0)

@Suite("Every colour that is read can be read")
struct PaletteTests {
    @Test("in the app and on the lock screen", arguments: Look.all.flatMap { look in Variant.all(of: look).map { (look, $0) } })
    func app(look: Look, variant: Variant) {
        let shade = { (role: KeyPath<Palette, Swatch>) in look.palette[keyPath: role].shade(variant.scheme, variant.contrast) }
        for (place, ground) in [("ground", shade(\.ground)), ("page", shade(\.page)), ("card", shade(\.card)), ("lock", shade(\.lock))] {
            expect("ink", shade(\.ink), on: place, ground, over: ground, atLeast: forText)
            expect("soft", shade(\.soft), on: place, ground, over: ground, atLeast: forText)
            expect("signalText", shade(\.signalText), on: place, ground, over: ground, atLeast: forText)
            expect("signal", shade(\.signal), on: place, ground, over: ground, atLeast: forSigns)
            expect("ink", shade(\.ink), on: "quiet on \(place)", shade(\.quiet), over: ground, atLeast: forText)
        }
        // the pages of the settings
        for (place, ground) in [("page", shade(\.page)), ("card", shade(\.card))] {
            expect("warning", shade(\.alerts.warning), on: place, ground, over: ground, atLeast: forText)
            expect("danger", shade(\.alerts.danger), on: place, ground, over: ground, atLeast: forText)
        }
        expect("onBadge", shade(\.alerts.onBadge), on: "badge", shade(\.alerts.badge), over: shade(\.card), atLeast: forSigns)
        expect("onDeep", shade(\.onDeep), on: "deep", shade(\.deep), over: shade(\.ground), atLeast: forText)
        expect("onSignal", shade(\.onSignal), on: "signal", shade(\.signal), over: shade(\.ground), atLeast: forText)
    }

    @Test("a warning is told apart from what is fine", arguments: Look.all.flatMap { look in Variant.all(of: look).map { (look, $0) } })
    func warning(look: Look, variant: Variant) {
        let parts = { (role: KeyPath<Palette, Swatch>) in look.palette[keyPath: role].shade(variant.scheme, variant.contrast).parts }
        for calm in [\Palette.signalText, \.ink, \.soft] {
            let distance = zip(parts(\.alerts.warning), parts(calm)).map { abs($0 - $1) }.max() ?? 0
            #expect(distance > 0.2, "\(distance.formatted(.number.precision(.fractionLength(2))))")
        }
    }

    /// It is light or dark as iOS is, also for a look that exists only by day or only at night.
    @Test("on a lock screen that does not follow the look", arguments: Look.all.filter { $0.scheme != nil }.flatMap { look in Variant.allCases.filter { $0.scheme != look.scheme }.map { (look, $0) } })
    func lockScreen(look: Look, variant: Variant) {
        let shade = { (role: KeyPath<Palette, Swatch>) in look.palette[keyPath: role].shade(variant.scheme, variant.contrast) }
        let ground = shade(\.lock)
        expect("ink", shade(\.ink), on: "lock", ground, over: ground, atLeast: forText)
        expect("soft", shade(\.soft), on: "lock", ground, over: ground, atLeast: forText)
        expect("onSignal", shade(\.onSignal), on: "signal", shade(\.signal), over: ground, atLeast: forText)
    }

    @Test("on the black of the Dynamic Island", arguments: Look.all, [ColorSchemeContrast.standard, .increased])
    func island(look: Look, contrast: ColorSchemeContrast) {
        let shade = { (role: KeyPath<Palette, Swatch>) in look.palette[keyPath: role].shade(.dark, contrast) }
        let black: Shade = 0x000000
        expect("ink", shade(\.ink), on: "island", black, over: black, atLeast: forText)
        expect("soft", shade(\.soft), on: "island", black, over: black, atLeast: forText)
        expect("signal", shade(\.signal), on: "island", black, over: black, atLeast: forSigns)
        expect("ink", shade(\.ink), on: "quiet on island", shade(\.quiet), over: black, atLeast: forText)
    }

    private func expect(_ name: String, _ text: Shade, on place: String, _ ground: Shade, over below: Shade, atLeast least: Double) {
        let ratio = Contrast.ratio(text, on: ground, over: below)
        #expect(ratio >= least, "\(name) on \(place) is \(ratio.formatted(.number.precision(.fractionLength(2)))) to 1, needs \(least)")
    }
}
