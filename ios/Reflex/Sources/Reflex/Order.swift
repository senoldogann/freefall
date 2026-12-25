import Foundation

/// Something the phone can do by itself, without a screen, a Mac or a model.
public enum Order: Equatable, Sendable {
    case alarm(Alarm)
    case timer(seconds: Int)
    /// `days` of the week it comes back on, 1 for Sunday, as in `Alarm`.
    case reminder(title: String, at: Date?, days: Set<Int>)
    /// Without an end it takes an hour.
    case event(title: String, start: Date, end: Date?, days: Set<Int>)
    case agenda(day: Date)
    case weather(day: Date, place: String?)
    case fact(Fact)
    case undo

    /// Whether it may be done for whoever holds a locked phone: it shows nothing of the owner and takes nothing away.
    public var isHarmless: Bool {
        switch self {
        case .alarm, .timer, .reminder, .event, .weather, .fact: true
        case .agenda, .undo: false
        }
    }
}

extension Order {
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
}

/// What the phone knows about itself.
public enum Fact: String, Equatable, Sendable, CaseIterable {
    case time, date, battery, version, storage
}
