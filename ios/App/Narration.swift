import Looks

/// Which of the steps are said aloud: one at a time, only the newest of those that came meanwhile, and none once the work is over or something else is being
/// said. The work never waits for any of it.
struct Narration {
    private var isSaying = false
    private var waiting: String?
    private var last: String?

    /// A new request may take the same step as the one before.
    mutating func begin() { (waiting, last) = (nil, nil) }

    /// A step stands in the island. What to say now, if anything.
    mutating func step(_ text: String, in phase: Phase, isAnotherSaid: Bool) -> String? {
        // the one that waited is out of date either way
        waiting = nil
        guard phase == .working, text != last else { return nil }
        if isSaying {
            waiting = text
            return nil
        }
        // an answer is not talked into, and a step is old by the time it is over
        guard !isAnotherSaid else { return nil }
        (isSaying, last) = (true, text)
        return text
    }

    /// The one before is said or was cut off. What to say next, if anything.
    mutating func said(in phase: Phase, isAnotherSaid: Bool) -> String? {
        isSaying = false
        guard let next = waiting else { return nil }
        waiting = nil
        return step(next, in: phase, isAnotherSaid: isAnotherSaid)
    }
}
