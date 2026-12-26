import SwiftUI

/// Draws a flight again and again while something is going on, and lets it rest otherwise. The only clock of the looks.
struct Running<Content: View>: View {
    let flight: Flight
    /// How loud it is right now. Asked for in every frame, because nobody announces it.
    let level: @MainActor () -> Double
    /// How often in a second. Nil draws only what changes.
    let rate: Double?
    @ViewBuilder let content: (Flight) -> Content
    @Environment(\.accessibilityReduceMotion) private var isStill
    @Environment(\.frozenTime) private var frozenTime
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        if let frozenTime {
            content(moment(at: frozenTime))
        } else {
            TimelineView(.animation(minimumInterval: rate.map { 1 / $0 }, paused: isResting)) { timeline in
                content(moment(at: Clock.seconds(at: timeline.date)))
            }
        }
    }

    /// With Reduce Motion nothing goes round, but the voice is still seen. Behind another app nothing is seen at all, and iOS
    /// draws as fast as it can there: a whole core was busy with it, and after 48 s of that iOS ended the app (2026-12-25).
    private var isResting: Bool { rate == nil || scenePhase == .background || (isStill && flight.phase != .listening) }

    private func moment(at time: Double) -> Flight {
        flight.with {
            $0.isStill = isStill
            $0.time = isStill ? 0 : time
            $0.level = flight.phase == .listening ? min(max(level(), 0), 1) : 0
        }
    }
}

/// The seconds since the first drawing. Shaders count in 32 bits: with those since 2001 they would see a new time only once a minute.
enum Clock {
    private static let start = Date.now

    static func seconds(at date: Date) -> Double { max(date.timeIntervalSince(start), 0) }
}

public extension EnvironmentValues {
    /// Stops the clock of the looks at a moment, for pictures that come out the same every time.
    @Entry var frozenTime: Double?
}
