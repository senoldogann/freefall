import SwiftUI

/// A colour of the look that is worn: light or dark, usual or increased contrast, whatever holds where it is drawn.
public struct Ink: ShapeStyle {
    let role: KeyPath<Palette, Swatch> & Sendable

    public func resolve(in environment: EnvironmentValues) -> Color { environment.colors[role] }
}

public extension ShapeStyle where Self == Ink {
    static var ground: Ink { Ink(role: \.ground) }
    static var page: Ink { Ink(role: \.page) }
    static var card: Ink { Ink(role: \.card) }
    static var quiet: Ink { Ink(role: \.quiet) }
    static var line: Ink { Ink(role: \.line) }
    static var ink: Ink { Ink(role: \.ink) }
    static var soft: Ink { Ink(role: \.soft) }
    static var signal: Ink { Ink(role: \.signal) }
    static var onSignal: Ink { Ink(role: \.onSignal) }
    static var signalText: Ink { Ink(role: \.signalText) }
    static var alert: Ink { Ink(role: \.alert) }
    static var deep: Ink { Ink(role: \.deep) }
    static var onDeep: Ink { Ink(role: \.onDeep) }
    static var warning: Ink { Ink(role: \.alerts.warning) }
    static var badge: Ink { Ink(role: \.alerts.badge) }
    static var onBadge: Ink { Ink(role: \.alerts.onBadge) }
    static var danger: Ink { Ink(role: \.alerts.danger) }
}

/// The same colours as values, for gradients and canvases: `@Environment(\.colors) private var colors`, then `colors.signal`.
@dynamicMemberLookup
public struct Colors: Equatable, Sendable {
    let look: Look
    let scheme: ColorScheme
    let contrast: ColorSchemeContrast
    /// Whether black and white text may follow iOS, which adapts it to what lies behind glass.
    let isInkAlive: Bool
    var palette: Palette { look.palette }

    public subscript(dynamicMember role: KeyPath<Palette, Swatch>) -> Color { self[role] }

    /// What a thing shines in: the colour of the look, or that of a warning once something has gone wrong.
    func light(in phase: Phase) -> Color { phase == .failed ? self[\.alert] : self[\.signal] }

    public subscript(role: KeyPath<Palette, Swatch>) -> Color {
        let shade = palette[keyPath: role].shade(scheme, contrast)
        return isInkAlive && role == \.ink && shade == (scheme == .dark ? 0xFFFFFF : 0x000000) ? .primary : shade.color
    }
}

public extension EnvironmentValues {
    var colors: Colors { Colors(look: look, scheme: colorScheme, contrast: colorSchemeContrast, isInkAlive: !isDrawnByIOS) }

    /// In the Dynamic Island and on the lock screen iOS draws our views by itself, long after we are asleep. An idle phone
    /// would draw text that follows iOS in the wrong colour there.
    @Entry internal(set) var isDrawnByIOS = false
}
