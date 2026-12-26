import Foundation

/// What the app of the trial asks its tunnel, and what that says.
enum Trial {
    static let tunnel = "dev.freefall.probe.route"

    enum Wish: Codable {
        /// The record this phone lets a Mac in with, for as long as the trial lasts.
        case begin(record: Data)
        case status
        case log
    }

    struct Status: Codable, Equatable {
        enum Phase: String, Codable { case waiting, opening, open, silent, lost }

        var phase = Phase.waiting
        var network = Network.unknown
        /// Without any network for so long, and still nobody let us in.
        var secondsInVain = 0
        /// What there was when it opened: the question of the trial.
        var openedOver: Network?
        var toOpen: Double?
        /// How long a page took to read, in milliseconds, with everything open already.
        var reads: [Double] = []
        var losses = 0
        var silences = 0
        var megabytes = 0
        var hasBeenLocked = false
        /// How often it was tried to get in, and whether that was ever without a network.
        var tries = 0
        var wasOffline = false
        /// There was a network again after it had opened.
        var isBack = false
        /// The longest time without a network after that, in seconds, and since when there is one again.
        var outage = 0
        var backSince: Date?

        /// What he is to do next. The tunnel sees by itself when it is done.
        enum Task: Int { case goOffline, comeBack, lookAround, lock, outage, wait, done }

        /// `away` is how long he was in other apps, which only the app of the trial knows.
        func next(away: TimeInterval) -> Task {
            if openedOver == nil { return .goOffline }
            if !isBack { return .comeBack }
            if away < 60, !hasBeenLocked { return .lookAround }
            if !hasBeenLocked { return .lock }
            if outage < 40 { return .outage }
            guard let backSince, Date.now.timeIntervalSince(backSince) >= 45 else { return network == .none ? .outage : .wait }
            return .done
        }

        var read: Double? { reads.isEmpty ? nil : reads.sorted()[reads.count / 2] }
    }

    enum Network: String, Codable { case unknown, none, wifi, mobile, other }
}
