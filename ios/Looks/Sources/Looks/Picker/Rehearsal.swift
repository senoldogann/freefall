import Foundation

/// A made-up request that a look plays when it is chosen, so that its motion is seen and not only its colours.
enum Rehearsal {
    static let still = HomeState(flight: Flight(phase: .idle, altitude: 0, heard: "", status: "", inquiry: nil), notices: [], needsPermission: false, hasPast: true)

    /// Each moment with how long it lasts.
    static let moments: [(HomeState, Duration)] = [
        (moment(.listening, 1, localized("Yarın sabah")), .seconds(0.7)),
        (moment(.listening, 1, localized("Yarın sabah 7'ye alarm kur")), .seconds(1.1)),
        (moment(.working, 0.92, localized("Alarm kuruluyor")), .seconds(0.8)),
        (moment(.working, 0.45, localized("Alarm kuruluyor")), .seconds(0.8)),
        (moment(.landed, 0, localized("Alarm yarın 07.00'de çalacak.")), .seconds(2.2)),
        (still, .zero),
    ]

    /// A voice nobody hears: louder and quieter like syllables.
    static func level() -> Double {
        let time = Date.now.timeIntervalSinceReferenceDate
        return abs(sin(time * 7)) * 0.55 + abs(sin(time * 3.1)) * 0.3
    }

    private static func moment(_ phase: Phase, _ altitude: Double, _ text: String) -> HomeState {
        let request = localized("Yarın sabah 7'ye alarm kur")
        return HomeState(
            flight: Flight(phase: phase, altitude: altitude, heard: phase == .listening ? text : request, status: phase == .listening ? "" : text, inquiry: nil),
            notices: [], needsPermission: false, hasPast: true
        )
    }
}
