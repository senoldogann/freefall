import SwiftUI

public extension View {
    /// Turns once in `period` seconds for as long as `isOn`, also in the Dynamic Island and on the lock screen, where a drawing
    /// stands still between two messages. With Reduce Motion it rests.
    func turning(every period: Double, isOn: Bool) -> some View { modifier(Turning(period: period, isOn: isOn)) }
}

private struct Turning: ViewModifier {
    let period: Double
    let isOn: Bool
    @Environment(\.accessibilityReduceMotion) private var isStill
    @Environment(\.isDrawnByIOS) private var isDrawnByIOS
    @Environment(\.frozenTime) private var frozenTime
    @Environment(\.scenePhase) private var scenePhase

    func body(content: Content) -> some View {
        if !isOn || isStill {
            content
        } else if let frozenTime {
            content.rotationEffect(angle(at: frozenTime))
        } else if isDrawnByIOS {
            // the hand of a clock is the only thing that moves there by itself
            if let hand = ClockHand.turning(every: period) { AnyView(content.turned(by: hand)) } else { content }
        } else {
            TimelineView(.animation(minimumInterval: 1 / 60, paused: scenePhase == .background)) { timeline in
                content.rotationEffect(angle(at: timeline.date.timeIntervalSinceReferenceDate))
            }
        }
    }

    private func angle(at time: Double) -> Angle { .radians(time.truncatingRemainder(dividingBy: period) / period * 2 * .pi) }
}

private extension View {
    func turned(by hand: any ViewModifier) -> any View { put(hand) }

    private func put<Hand: ViewModifier>(_ hand: Hand) -> any View { modifier(hand) }
}

/// WidgetKit turns the hands of clocks with an effect that is not public. It is found by its name, and where it is missing
/// nothing turns. The way comes from github.com/giljihun/ClockHandKit (MIT) and BasedHardware/omi.
private enum ClockHand {
    private struct Settings: Encodable {
        let period: Double
        let timeZone: TimeZone
        let anchor: [Double]
        /// iOS 27 wants to be told whether the time may be an idealized one.
        let honorIdealizedDate: Bool
    }

    static func turning(every period: Double) -> (any ViewModifier)? {
        guard let effect = _typeByName("9WidgetKit24_ClockHandRotationEffectV") as? any Decodable.Type,
              let settings = try? JSONEncoder().encode(Settings(period: period, timeZone: .current, anchor: [0.5, 0.5], honorIdealizedDate: false))
        else { return nil }
        return try? JSONDecoder().decode(effect, from: settings) as? any ViewModifier
    }
}
