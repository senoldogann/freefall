import ActivityKit
import Looks
import UIKit

/// Keeps the Dynamic Island in step with the conversation.
@MainActor
final class Island {
    private typealias Live = Activity<FlightAttributes>

    private var current: Live.ID?
    private var shown: IslandState?
    /// Until when what is shown may be believed. Only a word about the work itself makes that later.
    private var isTrueUntil: Date?

    var isShown: Bool { current != nil }

    init() {
        // what an earlier life of the app left behind is not true any more
        Task { await end(allBut: nil) }
    }

    /// Returns why it cannot be seen, if it cannot.
    @discardableResult
    func show(_ state: IslandState) -> String? {
        (shown, isTrueUntil) = (state, state.isTrueUntil(from: .now))
        let content = ActivityContent(state: state, staleDate: isTrueUntil)
        if let current {
            // a question has to be seen, whatever is on the screen
            let alert = state.inquiry.map { Self.alert(for: $0, sound: Self.sound) }
            Task { await Self.update(current, to: content, alert: alert) }
        } else if ActivityAuthorizationInfo().areActivitiesEnabled {
            do {
                current = try Live.request(attributes: FlightAttributes(), content: content).id
                Timing.mark("island")
            } catch {
                return "\(error)"
            }
            // one that was left over from an earlier life of the app would stay next to the new one
            Task { [current] in await end(allBut: current) }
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
        Task { [state, isTrueUntil] in await Self.update(current, to: ActivityContent(state: state, staleDate: isTrueUntil), alert: nil) }
    }

    /// Opens the large island for some seconds, about six on iOS 27.2, so that he sees at a glance that he is heard: another app may have taken the
    /// island, and then only a dot of ours is there. Without a sound, which the open microphone would hear.
    func open() {
        guard let current, let shown else { return }
        let alert = AlertConfiguration(title: "Freefall", body: "\(localized("Seni dinliyorum"))", sound: .named("silence.caf"))
        Task { [isTrueUntil] in await Self.update(current, to: ActivityContent(state: shown, staleDate: isTrueUntil), alert: alert) }
    }

    /// Opens the large island once more with the question that still waits there. Without a sound: he feels it (`Nudge.waits`).
    func askOnceMore() {
        guard let current, let shown, let inquiry = shown.inquiry else { return }
        Task { [isTrueUntil] in await Self.update(current, to: ActivityContent(state: shown, staleDate: isTrueUntil), alert: Self.alert(for: inquiry, sound: .named("silence.caf"))) }
    }

    private static func alert(for inquiry: Inquiry, sound: AlertConfiguration.AlertSound) -> AlertConfiguration {
        AlertConfiguration(title: "\(inquiry.question)", body: "\(inquiry.place): \(inquiry.content)", sound: sound)
    }

    #if DEBUG
    /// Opens the island so that it stays open, and changes its words twice a second for `seconds`. Tells how the alert was coded.
    func stay(for seconds: Int) async -> String {
        guard let current, var state = shown else { return "there is no island" }
        let alert = AlertConfiguration(title: "Freefall", body: "deneme", sound: Self.sound)
        do {
            let staying = try alert.staying()
            await Self.update(current, to: ActivityContent(state: state, staleDate: nil), alert: staying.alert)
            for step in 1...(seconds * 2) {
                try await Task.sleep(for: .milliseconds(500))
                state.text = "kelime \(step)"
                await Self.update(current, to: ActivityContent(state: state, staleDate: nil), alert: nil)
            }
            return "the island was told to stay: \(staying.coded)"
        } catch {
            return "the island cannot be told to stay: \(error)"
        }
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
            await end(allBut: nil)
            UIApplication.shared.endBackgroundTask(time)
        }
    }

    /// Ends all but `kept` and the one that is shown by then. They are looked up beside the main thread but chosen on it: when a
    /// button starts the app, the new one is asked for at the same moment, and must not end with the old ones.
    private func end(allBut kept: Live.ID?) async {
        for id in await Self.all() where id != kept && id != current { await Self.end(id) }
    }

    private nonisolated static func all() async -> [Live.ID] { Live.activities.map(\.id) }

    private nonisolated static func update(_ id: Live.ID, to content: ActivityContent<IslandState>, alert: AlertConfiguration?) async {
        for flight in Live.activities where flight.id == id { await flight.update(content, alertConfiguration: alert) }
    }

    private nonisolated static func end(_ id: Live.ID) async {
        for flight in Live.activities where flight.id == id { await flight.end(nil, dismissalPolicy: .immediate) }
    }
}
