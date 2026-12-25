import SwiftUI

public extension Look {
    /// The head-up display of a jet at night: thin light on a dark pane. The marker in the middle is Freefall itself, the world
    /// moves around it, and the right edge of the phone is the way down.
    static let hud = Look(
        id: "hud",
        name: "Gece Uçuşu",
        motto: "Gece uçan bir jetin camına düşen ince ışık.",
        palette: .hud,
        type: TypeStyle(
            wordmark: Cut(.cockpit, .headline, .semibold),
            state: Cut(.cockpit, .subheadline, .semibold),
            sentence: Cut(.cockpit, .title, .regular),
            question: Cut(.cockpit, .title, .regular),
            place: Cut(.cockpit, .title3, .regular),
            heading: Cut(.cockpit, .headline, .semibold),
            body: Cut(.cockpit, .body, .regular),
            detail: Cut(.cockpit, .subheadline, .regular),
            label: Cut(.cockpit, .subheadline, .semibold),
            number: Cut(.cockpit, .largeTitle, .regular)
        ),
        corners: Corners(style: .cut, chip: 6, button: 8, control: 10, card: 10, island: 9),
        // like a machine: it starts at once, stops exactly, and nothing swings
        motion: Motion(
            settle: .easeOut(duration: 0.55),
            flow: .easeOut(duration: 0.24),
            quick: .easeOut(duration: 0.12),
            drift: .linear(duration: 0.3),
            entrance: .fade,
            wording: .fade,
            stageRate: StageRate(listening: 60, working: 60, asking: 20)
        ),
        glyphs: .lucide,
        surface: .solid,
        titleBar: .own,
        scheme: .dark,
        drawing: HudDrawing.self
    )
}

enum HudDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { HudStage(flight: flight).hudAmber(during: flight.phase) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func badge(_ flight: Flight) -> some View { HudBadge(flight: flight).hudAmber(during: flight.phase) }
    static func mark(_ flight: Flight) -> some View { HudMark(flight: flight).hudAmber(during: flight.phase) }
    static func home(_ parts: HomeParts) -> some View { HudHome(parts: parts) }
}
