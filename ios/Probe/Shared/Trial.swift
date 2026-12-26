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
        enum Phase: String, Codable { case waiting, opening, open, lost }

        var phase = Phase.waiting
        /// Why it is not open yet, for whoever looks into it.
        var why = ""
        var isOnMobileDataOnly = false
        var openedAt: Date?
        var toOpen: Double?
        /// How long a page took to read, in milliseconds.
        var reads: [Double] = []
        var losses = 0
        var megabytes = 0

        var read: Double? { reads.isEmpty ? nil : reads.sorted()[reads.count / 2] }
    }
}
