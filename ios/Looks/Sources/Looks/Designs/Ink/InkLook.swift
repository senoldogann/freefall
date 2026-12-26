import SwiftUI

public extension Look {
    /// One drop of ink on wet paper.
    static let ink = Look(
        id: "ink",
        name: "Mürekkep",
        motto: "Islak kâğıda düşen bir damla mürekkep.",
        palette: .ink,
        type: .ink,
        corners: Corners(style: .round, chip: 3, button: 4, control: 4, card: 5, island: 9),
        motion: Motion(
            settle: .spring(duration: 1.1, bounce: 0),
            flow: .spring(duration: 0.9, bounce: 0),
            quick: .spring(duration: 0.5, bounce: 0),
            // edges go on moving when the rest has come to a stop
            drift: .spring(duration: 2.4, bounce: 0),
            entrance: .focus(7),
            wording: .focus(9),
            stageRate: StageRate(listening: 30, working: 30, asking: nil)
        ),
        glyphs: .phosphor,
        surface: .solid,
        titleBar: .own,
        scheme: nil,
        drawing: InkDrawing.self
    )
}

enum InkDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { InkStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { InkBackdrop() }
    static func badge(_ flight: Flight) -> some View { InkBadge(flight: flight) }
    static func mark(_ flight: Flight) -> some View { InkMark(flight: flight) }
    static func home(_ parts: HomeParts) -> some View { InkHome(parts: parts) }
}

extension Palette {
    /// Cool white paper and blue-black ink, or white ink on the same paper at night. Vermilion is the colour of the seal and
    /// stands only where the owner is needed.
    static let ink = Palette(
        ground: Swatch(light: 0xF3F5F7, dark: 0x0A0D12, lightContrast: 0xFFFFFF, darkContrast: 0x000000),
        page: Swatch(light: 0xE9EDF1, dark: 0x0E1218),
        card: Swatch(light: 0xFFFFFF, dark: 0x171C24),
        lock: Swatch(light: 0xF7F9FB, dark: 0x0D1117),
        quiet: Swatch(light: Shade(0x12233A, opacity: 0.10), dark: Shade(0xDCE8F5, opacity: 0.17)),
        line: Swatch(light: Shade(0x12233A, opacity: 0.20), dark: Shade(0xDCE8F5, opacity: 0.22)),
        ink: Swatch(light: 0x0C1524, dark: 0xF1F5F9, lightContrast: 0x000000, darkContrast: 0xFFFFFF),
        soft: Swatch(light: 0x4A5769, dark: 0xA3AFBE, lightContrast: 0x2C3747, darkContrast: 0xD0D9E3),
        signal: Swatch(light: 0xCF3820, dark: 0xD13A24, lightContrast: 0xA92410, darkContrast: 0xF0654C),
        onSignal: Swatch(light: 0xFFFFFF, dark: 0xFFFFFF, lightContrast: 0xFFFFFF, darkContrast: 0x000000),
        // ink thinned with water
        signalText: Swatch(light: 0x2B4A72, dark: 0x9FBADB, lightContrast: 0x17325A, darkContrast: 0xC3D7EF),
        alert: Swatch(light: 0x2B4A72, dark: 0x9FBADB, lightContrast: 0x17325A, darkContrast: 0xC3D7EF),
        deep: Swatch(light: 0x13233B, dark: 0x45628A, lightContrast: 0x000A1C, darkContrast: 0x2F4C75),
        onDeep: Swatch(light: 0xFFFFFF, dark: 0xFFFFFF),
        alerts: Alerts(warning: vermilion, badge: 0xCF3820, onBadge: 0xFFFFFF, danger: vermilion)
    )

    /// The colour of the seal as text.
    static let vermilion = Swatch(light: 0xB42C16, dark: 0xF4806A, lightContrast: 0x8F1D0B, darkContrast: 0xFFA999)
}

extension TypeStyle {
    static let ink = ink(sentence: Cut(.paper, .largeTitle, .semibold))

    /// What is said is set large like the first line of a chapter, unless there is too much of it.
    static func ink(sentence: Cut) -> TypeStyle {
        TypeStyle(
            wordmark: Cut(.paper, .headline, .semibold),
            state: Cut(.paper, .title3, .regular),
            sentence: sentence,
            question: sentence,
            place: Cut(.paper, .title3, .regular),
            heading: Cut(.paper, .headline, .semibold),
            body: Cut(.paper, .body, .regular),
            detail: Cut(.paper, .subheadline, .regular),
            label: Cut(.paper, .subheadline, .semibold),
            number: Cut(.paper, .largeTitle, .semibold)
        )
    }
}
