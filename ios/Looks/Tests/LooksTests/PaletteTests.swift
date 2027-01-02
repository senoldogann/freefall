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

    @Test("in the chats and their list", arguments: Look.all.flatMap { look in Variant.all(of: look).map { (look, $0) } })
    func chats(look: Look, variant: Variant) {
        let shade = { (role: KeyPath<Palette, Swatch>) in look.palette[keyPath: role].shade(variant.scheme, variant.contrast) }
        let ground = shade(\.ground)
        let chatGround = variant.scheme == .dark ? Shade(0x000000, opacity: 0.45) : ground
        let card = shade(\.card)
        let quiet = shade(\.quiet)

        // on the darkened chat ground
        expect("ink", shade(\.ink), on: "chatGround", chatGround, over: ground, atLeast: forText)
        expect("soft", shade(\.soft), on: "chatGround", chatGround, over: ground, atLeast: forText)
        expect("signalText", shade(\.signalText), on: "chatGround", chatGround, over: ground, atLeast: forText)
        expect("warning", shade(\.alerts.warning), on: "chatGround", chatGround, over: ground, atLeast: forText)
        expect("danger", shade(\.alerts.danger), on: "chatGround", chatGround, over: ground, atLeast: forText)
        expect("signal", shade(\.signal), on: "chatGround", chatGround, over: ground, atLeast: forSigns)
        for tint in ChatGroup.Tint.allCases {
            expect("tint.\(tint.rawValue)", tint.swatch.shade(variant.scheme, variant.contrast), on: "chatGround", chatGround, over: ground, atLeast: forSigns)
        }

        // chips, bubbles and keys on quiet surfaces
        let quietOnChat = variant.scheme == .dark ? blend(quiet, over: blend(chatGround, over: ground)) : blend(quiet, over: ground)
        let quietOnCard = blend(quiet, over: card)
        expect("ink", shade(\.ink), on: "quiet on chatGround", quietOnChat, over: quietOnChat, atLeast: forText)
        expect("soft", shade(\.soft), on: "quiet on chatGround", quietOnChat, over: quietOnChat, atLeast: forSigns)
        expect("ink", shade(\.ink), on: "quiet on card", quietOnCard, over: quietOnCard, atLeast: forText)
        expect("warning", shade(\.alerts.warning), on: "quiet on card", quietOnCard, over: quietOnCard, atLeast: forText)
        expect("signalText", shade(\.signalText), on: "quiet on card", quietOnCard, over: quietOnCard, atLeast: forText)
        expect("soft", shade(\.soft), on: "quiet on card", quietOnCard, over: quietOnCard, atLeast: forSigns)

        // quiet buttons on a card must be distinguishable from the card itself
        let cardGap = zip(card.parts, quietOnCard.parts).map { abs($0 - $1) }.max() ?? 0
        #expect(cardGap >= 0.04, "quiet on card is indistinguishable (\(cardGap.formatted(.number.precision(.fractionLength(3)))))")

        // action keys on cards
        expect("onDeep", shade(\.onDeep), on: "deep on card", shade(\.deep), over: card, atLeast: forText)
        expect("onSignal", shade(\.onSignal), on: "signal on card", shade(\.signal), over: card, atLeast: forText)
    }

    private func blend(_ top: Shade, over bottom: Shade) -> Shade {
        let parts = zip(top.parts, bottom.parts).map { $0 * top.opacity + $1 * (1 - top.opacity) }
        let hex = UInt32((parts[0] * 255).rounded()) << 16 | UInt32((parts[1] * 255).rounded()) << 8 | UInt32((parts[2] * 255).rounded())
        return Shade(hex, opacity: 1)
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
