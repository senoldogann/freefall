import Reflex
import UIKit

/// Listens when a button of the phone brought the app to the front, and gives the front back to the app that was there.
@MainActor
final class Visitor {
    private var inFrontSince: ContinuousClock.Instant?
    /// Begins anew after something lay over the app, such as a question of iOS, which counts in the same way.
    private var activeSince: ContinuousClock.Instant?
    /// Looks again and again whether it is time to leave. Nil unless a button opened the app.
    private var stay: Task<Void, Never>?
    /// The microphone is open, or there is nothing left to listen to.
    private var isReady = false
    /// When the app last tried to leave, in whichever way.
    private var tried: ContinuousClock.Instant?

    init() {
        let center = NotificationCenter.default
        center.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.cameToFront() }
        }
        center.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.leftFront() }
        }
    }

    /// Begins to listen or ends the sentence.
    func press(on button: String) async throws {
        let assistant = Assistant.shared
        let press = assistant.press
        let isVisit = Visit.isOpened(inFrontFor: inFrontSince.map { ContinuousClock.now - $0 })
        if press == .begin { Timing.begin(button) }
        // iOS forgets it within a second
        if isVisit, stay == nil { assistant.lookWhoIsCovered() }
        // the sentence ends now, and not when the app has arrived in front
        if press == .end { Task { await assistant.endSentence() } }
        // neither the microphone nor the island opens to an app that is still on its way
        guard await comesToFront(within: .seconds(3)) else { throw Ear.Failure.locked }
        // the same press can come once more while the app is about to leave
        if isVisit, stay == nil { leaveSoon(isReady: press != .begin) }
        guard press == .begin else { return }
        Timing.mark("in front")
        do {
            try await assistant.listenBehindOthers()
            isReady = true
            leaveIfDue()
        } catch {
            // the owner reads why until the visit is over
            assistant.explain(error)
        }
    }

    /// Whether the app is in front, or gets there in time. iOS agrees to bring an app forward before it has happened, and also
    /// on a locked phone, where it does not happen.
    private func comesToFront(within time: Duration) async -> Bool {
        let end = ContinuousClock.now + time
        while UIApplication.shared.applicationState != .active {
            guard ContinuousClock.now < end, !Task.isCancelled else { return false }
            try? await Task.sleep(for: .milliseconds(20))
        }
        return true
    }

    /// Whatever the Mac was asked before was lost with the last connection.
    func macCame() {
        tried = nil
        leaveIfDue()
    }

    private func cameToFront() {
        inFrontSince = inFrontSince ?? .now
        activeSince = .now
    }

    private func leftFront() {
        if stay != nil { Timing.mark("made way") }
        inFrontSince = nil
        stay?.cancel()
        stay = nil
        Assistant.shared.openIsland()
    }

    private func leaveSoon(isReady: Bool) {
        self.isReady = isReady
        tried = nil
        stay = Task {
            while !Task.isCancelled {
                leaveIfDue()
                try? await Task.sleep(for: .milliseconds(100))
            }
        }
    }

    private func leaveIfDue() {
        guard stay != nil, let activeSince, UIApplication.shared.applicationState == .active else { return }
        let now = ContinuousClock.now
        switch Visit.step(after: now - activeSince, isReady: isReady, hasMac: Assistant.shared.isScreenInReach, sinceTried: tried.map { now - $0 }) {
        case .stay: return
        case .askMac: Assistant.shared.stepAside()
        case .goHome: UIApplication.shared.goHome()
        }
        tried = now
    }
}

extension UIApplication {
    /// Does what a swipe up does. iOS has no official way for an app to leave the front.
    fileprivate func goHome() {
        let suspend = NSSelectorFromString("suspend")
        if responds(to: suspend) { perform(suspend) }
    }
}
