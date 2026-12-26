import Foundation
import Synchronization
import os

/// How much of the 50 MB is left that iOS allows a tunnel. Whoever takes more is ended without a word, and the way into the phone with him,
/// which cannot be had again on mobile data.
enum Pressure {
    /// With less than this left what comes in is dropped, as on any network that is full: whoever sent it sends it again, and more slowly.
    private static let least = 12 << 20
    private static let packetsPerLook = 32
    private static let step = 4

    private struct Seen {
        var packets = 0
        var isTight = false
        var dropped = 0
        /// The most it was, in steps, and how much had come in until then.
        var most = 0
        var bytes = 0
    }

    private static let seen = Mutex(Seen())

    /// Whether there is room for a packet of this length.
    static func takes(_ length: Int) -> Bool {
        seen.withLock { seen in
            seen.packets += 1
            seen.bytes += length
            if seen.packets.isMultiple(of: packetsPerLook) { look(&seen) }
            if seen.isTight { seen.dropped += 1 }
            return !seen.isTight
        }
    }

    private static func look(_ seen: inout Seen) {
        let isTight = os_proc_available_memory() < least
        if isTight != seen.isTight { Diary.note(isTight ? "no room, packets are dropped" : "room again, \(seen.dropped) packets were dropped") }
        seen.isTight = isTight
        let most = Diary.megabytes / step
        guard most > seen.most else { return }
        seen.most = most
        Diary.note("more memory than ever, after \(seen.bytes >> 10) KB came in. \(Diary.ofGo)")
    }
}
