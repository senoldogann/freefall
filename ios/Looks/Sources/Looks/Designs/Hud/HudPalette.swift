import SwiftUI

extension Palette {
    /// One phosphor green in several strengths.
    static let hud = Palette(phosphor: green, pale: Swatch(night: 0x86C7A1, contrast: 0xB9EFCF), warning: green, card: 0x0C1410)

    /// The same green, but what has failed stands in amber.
    fileprivate static let hudLog = Palette(phosphor: green, pale: hud.soft, warning: amber, card: 0x0C1410)

    /// Lines, signs and notes in amber. What says yes stays green, as everywhere in a cockpit.
    fileprivate static let hudAmber = Palette(phosphor: amber, pale: Swatch(night: 0xD0AE66, contrast: 0xF2D79C), warning: amber, card: 0x15100A)

    private static let green = Swatch(night: 0x3DF58C, contrast: 0x74FFB0)
    private static let amber = Swatch(night: 0xFFB000, contrast: 0xFFC84A)

    private init(phosphor: Swatch, pale: Swatch, warning: Swatch, card: Shade) {
        let night = Swatch(night: 0x040706, contrast: 0x000000), dark = Swatch(night: 0x03130A, contrast: 0x000000)
        self.init(
            ground: night,
            page: night,
            card: Swatch(night: card, contrast: 0x000000),
            lock: night,
            quiet: phosphor.faded(0.17, contrast: 0.26),
            line: phosphor.faded(0.38, contrast: 0.85),
            ink: Swatch(night: 0xDDFFEB, contrast: 0xFFFFFF),
            soft: pale,
            signal: phosphor,
            onSignal: dark,
            signalText: warning,
            alert: warning,
            deep: Self.green,
            onDeep: dark,
            // the two colours a cockpit warns in
            alerts: Alerts(warning: Self.amber, badge: Self.amber, onBadge: dark, danger: Swatch(night: 0xFF6B61, contrast: 0xFF9C95))
        )
    }
}

private extension Swatch {
    /// The look exists only at night.
    init(night: Shade, contrast: Shade) { self.init(light: night, dark: night, lightContrast: contrast, darkContrast: contrast) }

    func faded(_ usual: Double, contrast: Double) -> Swatch {
        Swatch(night: Shade(dark.hex, opacity: usual), contrast: Shade(darkContrast.hex, opacity: contrast))
    }
}

extension View {
    /// Everything inside in amber while the owner is needed: he has to decide, or something went wrong.
    func hudAmber(during phase: Phase) -> some View { modifier(HudVariant(name: "amber", isOn: phase == .asking || phase == .failed, palette: .hudAmber, sentence: nil)) }

    /// Everything inside in amber, because it is a warning.
    func hudAmber() -> some View { modifier(HudVariant(name: "amber", isOn: true, palette: .hudAmber, sentence: nil)) }

    /// Amber only for what has failed.
    func hudLog() -> some View { modifier(HudVariant(name: "log", isOn: true, palette: .hudLog, sentence: nil)) }

    /// A long answer in smaller letters than a short one.
    func hudSentence(of length: Int) -> some View {
        modifier(HudVariant(name: "long", isOn: length > 56, palette: nil, sentence: Cut(.cockpit, .title2, .regular)))
    }
}

/// Hands on the look that is worn with some of it changed. SwiftUI knows a look by its name, so every variant has its own.
private struct HudVariant: ViewModifier {
    let name: String
    let isOn: Bool
    let palette: Palette?
    let sentence: Cut?
    @Environment(\.look) private var look

    func body(content: Content) -> some View { content.environment(\.look, isOn ? variant : look) }

    private var variant: Look {
        let type = look.type
        return Look(
            id: Look.ID(rawValue: "\(look.id.rawValue).\(name)"), name: look.called.name, motto: look.called.motto, palette: palette ?? look.palette,
            type: TypeStyle(
                wordmark: type.wordmark, state: type.state, sentence: sentence ?? type.sentence, question: type.question, place: type.place,
                heading: type.heading, body: type.body, detail: type.detail, label: type.label, number: type.number
            ),
            corners: look.corners, motion: look.motion, glyphs: look.glyphs, surface: look.surface, titleBar: look.titleBar, scheme: look.scheme, drawing: look.drawing
        )
    }
}
