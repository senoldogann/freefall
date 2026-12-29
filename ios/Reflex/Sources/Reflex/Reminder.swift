import Foundation

/// When he is asked once more, because he may not have heard that something waits for his yes. Nobody waits longer than 45 s for that
/// (`TIME_TO_ANSWER` in `mac/src/consent.rs`), and three questions in the log ended like this (2026-12-28).
public enum Reminder {
    static let patience = Duration.seconds(20)
    /// Whoever has just heard the question to its end is still thinking about it.
    static let pause = Duration.seconds(8)
    /// After this there would be no time left to answer.
    static let last = Duration.seconds(35)

    /// Counted from the question, whose last word was said after `spoken`. Nil: not at all.
    public static func due(spoken: Duration) -> Duration? {
        let time = max(patience, spoken + pause)
        return time <= last ? time : nil
    }
}
