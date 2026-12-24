import Foundation

/// Something the phone can do by itself, without a screen, a Mac or a model.
public enum Order: Equatable, Sendable {
    case alarm(Alarm)
    case timer(seconds: Int)
    case reminder(title: String, at: Date?)
    case event(title: String, start: Date)
    case agenda(day: Date)
    case weather(day: Date, place: String?)
    case fact(Fact)
    case undo
}

public struct Alarm: Equatable, Sendable {
    /// The first time it rings.
    public let at: Date
    /// Days of the week it comes back on, 1 for Sunday. Empty: it rings once.
    public let days: Set<Int>
    public let label: String

    public init(at: Date, days: Set<Int>, label: String) {
        self.at = at
        self.days = days
        self.label = label
    }
}

/// What the phone knows about itself.
public enum Fact: String, Equatable, Sendable, CaseIterable {
    case time, date, battery, version, storage
}
