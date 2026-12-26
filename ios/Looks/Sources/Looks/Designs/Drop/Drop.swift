import SwiftUI

public extension Look {
    /// A drop hangs from the ceiling, listens, lets go and falls: the only look that shows what the app is called after.
    static let drop = Look(
        id: "drop",
        name: "Damla",
        motto: "Tavandan sarkan, düşen ve konan bir damla sıvı cam.",
        palette: Palette(
            ground: Swatch(light: 0xE6EFED, dark: 0x06110F, lightContrast: 0xFFFFFF, darkContrast: 0x000000),
            page: Swatch(light: 0xEAF1EF, dark: 0x0B1816),
            card: Swatch(light: 0xFFFFFF, dark: 0x142624),
            lock: Swatch(light: 0xFFFFFF, dark: 0x0D1D1B),
            quiet: Swatch(light: Shade(0x2B6660, opacity: 0.14), dark: Shade(0x8FD8CE, opacity: 0.2)),
            line: Swatch(light: Shade(0x12403C, opacity: 0.2), dark: Shade(0xBFEDE6, opacity: 0.2)),
            ink: Swatch(light: 0x0B2421, dark: 0xEDF8F6, lightContrast: 0x000000, darkContrast: 0xFFFFFF),
            soft: Swatch(
                light: Shade(0x0B2421, opacity: 0.72), dark: Shade(0xEDF8F6, opacity: 0.7),
                lightContrast: Shade(0x000000, opacity: 0.86), darkContrast: Shade(0xFFFFFF, opacity: 0.88)
            ),
            signal: Swatch(light: 0x007A72, dark: 0x4FDCCB, lightContrast: 0x005C56, darkContrast: 0x86F2E4),
            onSignal: Swatch(light: 0xFFFFFF, dark: 0x04211E),
            signalText: Swatch(light: 0x00645D, dark: 0x6FE6D7, lightContrast: 0x004A45, darkContrast: 0xA5F7EC),
            alert: Swatch(light: 0x00645D, dark: 0x6FE6D7, lightContrast: 0x004A45, darkContrast: 0xA5F7EC),
            deep: Swatch(light: 0x00665F, dark: 0x0A756D, lightContrast: 0x004F49, darkContrast: 0x00625B),
            onDeep: Swatch(light: 0xFFFFFF, dark: 0xFFFFFF),
            alerts: .usual
        ),
        type: .usual(reading: .rounded, display: .soft),
        corners: Corners(style: .smooth, chip: 14, button: 20, control: 22, card: 30, island: 17),
        motion: Motion(
            settle: .spring(duration: 0.95, bounce: 0.38),
            flow: .spring(duration: 0.6, bounce: 0.16),
            quick: .spring(duration: 0.38, bounce: 0.28),
            drift: .smooth(duration: 1.4),
            entrance: .grow(0.94),
            wording: .focus(9),
            stageRate: StageRate(listening: 40, working: 40, asking: 20)
        ),
        glyphs: .phosphor,
        surface: .glass,
        titleBar: .own,
        scheme: nil,
        drawing: DropDrawing.self
    )
}

enum DropDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { DropStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { DropBackdrop() }
    static func badge(_ flight: Flight) -> some View { DropBadge(flight: flight) }
    static func home(_ parts: HomeParts) -> some View { DropHome(parts: parts) }
}
