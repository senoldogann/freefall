import Foundation

/// How often the phone has slept since the diary was last told. iOS puts it to sleep every few seconds while it lies there, and a line for
/// each time would push out the lines that say why the tunnel ended.
struct Naps: Equatable {
    /// So many wakes are one line, which also shows that the tunnel was still alive then.
    static let mostCounted = 50
    /// A sleep of this many seconds is told at once.
    static let long: TimeInterval = 60
    static let none = Naps(count: 0, longest: 0)

    let count: Int
    let longest: TimeInterval

    /// One more sleep of so many seconds.
    func with(_ slept: TimeInterval) -> Naps { Naps(count: count + 1, longest: max(longest, slept)) }

    /// What the diary is told, once there is enough to tell.
    var line: String? {
        guard count >= Self.mostCounted || longest >= Self.long else { return nil }
        return "the phone woke \(count) times, the longest sleep took \(Int(longest)) s"
    }
}
