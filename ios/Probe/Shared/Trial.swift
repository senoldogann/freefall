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

        var read: Double? { reads.isEmpty ? nil : reads.sorted()[reads.count / 2] }
    }

    enum Network: String, Codable { case unknown, none, wifi, mobile, other }
}
