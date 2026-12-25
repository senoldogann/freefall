import ActivityKit
import Looks
import UIKit

/// Keeps the Dynamic Island in step with the conversation.
@MainActor
final class Island {
    private typealias Live = Activity<FlightAttributes>

    private var current: Live.ID?
    private var shown: IslandState?

    var isShown: Bool { current != nil }

    init() {
        // what an earlier life of the app left behind is not true any more
        Task { await Self.end(allBut: current) }
    }

    /// Returns why it cannot be seen, if it cannot.
    @discardableResult
    func show(_ state: IslandState) -> String? {
        shown = state
        let content = ActivityContent(state: state, staleDate: nil)
        if let current {
            // a question has to be seen, whatever is on the screen
            let alert = state.inquiry.map { AlertConfiguration(title: "\($0.question)", body: "\($0.place): \($0.content)", sound: Self.sound) }
            Task { await Self.update(current, to: content, alert: alert) }
        } else if ActivityAuthorizationInfo().areActivitiesEnabled {
            do {
                current = try Live.request(attributes: FlightAttributes(), content: content).id
                Timing.mark("island")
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

    /// Shows the same in other clothes. iOS draws it anew only when it is told something.
    func change(into outfit: Outfit) {
        guard let current, var state = shown, state.outfit != outfit else { return }
        state.outfit = outfit
        shown = state
        Task { [state] in await Self.update(current, to: ActivityContent(state: state, staleDate: nil), alert: nil) }
    }

    #if DEBUG
    /// Opens the island as a question does, to see its large form.
    func open() {
        guard let current, let shown else { return }
        Task { await Self.update(current, to: ActivityContent(state: shown, staleDate: nil), alert: AlertConfiguration(title: "Freefall", body: "deneme", sound: Self.sound)) }
    }
    #endif

    /// Tests at night make no sound.
    private static var sound: AlertConfiguration.AlertSound {
        #if DEBUG
        if Loudspeaker.isSilent { return .named("silence.caf") }
        #endif
        return .default
    }

    /// Asks iOS for the time it takes: an app that neither listens nor speaks falls asleep, and an island that is still there
    /// then goes on telling the last thing.
    func end(after delay: Duration) {
        guard current != nil else { return }
        current = nil
        let time = UIApplication.shared.beginBackgroundTask()
        Task {
            try? await Task.sleep(for: delay)
            await Self.end(allBut: current)
            UIApplication.shared.endBackgroundTask(time)
        }
    }

    private nonisolated static func update(_ id: Live.ID, to content: ActivityContent<IslandState>, alert: AlertConfiguration?) async {
        for flight in Live.activities where flight.id == id { await flight.update(content, alertConfiguration: alert) }
    }

    private nonisolated static func end(allBut kept: Live.ID?) async {
        for flight in Live.activities where flight.id != kept { await flight.end(nil, dismissalPolicy: .immediate) }
    }
}
