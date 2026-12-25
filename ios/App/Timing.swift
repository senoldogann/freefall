import Synchronization

/// How long it takes from a button until the owner is heard, for whoever makes that faster. Only debug builds measure.
enum Timing {
    #if DEBUG
    private static let marks = Mutex<[(name: String, time: ContinuousClock.Instant)]>([])
    #endif

    static func begin(_ button: String) {
        #if DEBUG
        marks.withLock { $0 = [(button, .now)] }
        #endif
    }

    /// Only the first time counts.
    static func mark(_ name: String) {
        #if DEBUG
        marks.withLock { marks in
            if !marks.isEmpty, !marks.contains(where: { $0.name == name }) { marks.append((name, .now)) }
        }
        #endif
    }

    /// Nil if no button was pressed.
    static func end() -> String? {
        #if DEBUG
        let marks = marks.withLock { marks in
            defer { marks = [] }
            return marks
        }
        guard let press = marks.first else { return nil }
        let times = marks.dropFirst().map { "\($0.name) after \(Int(($0.time - press.time) / .milliseconds(1))) ms" }
        return "\(press.name): \(times.joined(separator: ", "))"
        #else
        return nil
        #endif
    }
}
