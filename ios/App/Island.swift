import ActivityKit

/// Keeps the Dynamic Island in step with the conversation.
@MainActor
final class Island {
    private typealias Flight = Activity<FlightAttributes>

    private var current: Flight.ID?

    /// Returns why it cannot be seen, if it cannot.
    @discardableResult
    func show(_ phase: Phase, _ text: String, altitude: Double) -> String? {
        let content = ActivityContent(state: FlightAttributes.ContentState(phase: phase, text: text, altitude: altitude), staleDate: nil)
        if let current {
            // a question has to be seen, whatever is on the screen
            let alert = phase == .asking ? AlertConfiguration(title: "Freefall soruyor", body: "\(text)", sound: .default) : nil
            Task { await Self.update(current, to: content, alert: alert) }
        } else if ActivityAuthorizationInfo().areActivitiesEnabled {
            do {
                current = try Flight.request(attributes: FlightAttributes(), content: content).id
            } catch {
                return "\(error)"
            }
            // one that was left over from an earlier life of the app would stay next to the new one
            Task { [current] in await Self.end(allBut: current) }
        } else {
            return "Live Activities are off"
        }
        return nil
    }

    func end(after delay: Duration) {
        guard current != nil else { return }
        current = nil
        Task {
            try? await Task.sleep(for: delay)
            await Self.end(allBut: current)
        }
    }

    private nonisolated static func update(_ id: Flight.ID, to content: ActivityContent<FlightAttributes.ContentState>, alert: AlertConfiguration?) async {
        for flight in Flight.activities where flight.id == id { await flight.update(content, alertConfiguration: alert) }
    }

    private nonisolated static func end(allBut kept: Flight.ID?) async {
        for flight in Flight.activities where flight.id != kept { await flight.end(nil, dismissalPolicy: .immediate) }
    }
}
