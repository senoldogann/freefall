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
    /// What is nearest around him, by the word for a kind of place or a name.
    case near(String)
    case fact(Fact)
    /// Worked out already, from nothing but what was said and the date.
    case answer(String)
    case exchange(Exchange)
    case chance(Chance)
    case loudness(Loudness)
    /// Which alarms were set here.
    case alarms
    /// They are not to ring any more.
    case silence(Silenced)
    /// Another app, or a page in it, by the first of these links that opens anything. A name in braces stands for the number that the phone
    /// has for this person.
    case visit(links: [String], app: String)
    /// Puts a text on the clipboard.
    case copy(String)
    /// Whom the owner means by this name, as his contacts write it.
    case person(String)
    /// Where he stands now is this place of his.
    case here(String)
    /// A plan of this place is about to be made, and the phone is to watch it.
    case watch(String)
    /// Where this place of his is, is not to be kept any more. The phone asks before it does that.
    case forgetPlace(String)
    case undo

    /// Whether nothing is different afterwards.
    public var changesNothing: Bool {
        switch self {
        case .agenda, .weather, .near, .fact, .answer, .exchange, .chance, .alarms, .person: true
        case .alarm, .timer, .reminder, .event, .loudness, .silence, .visit, .copy, .here, .watch, .forgetPlace, .undo: false
        }
    }

    /// Whether it may be done for whoever holds a locked phone: it shows nothing of the owner and takes nothing away.
    public var isHarmless: Bool {
        switch self {
        case .alarm, .timer, .reminder, .event, .weather, .fact, .answer, .exchange, .chance, .loudness: true
        case .near, .agenda, .alarms, .silence, .visit, .copy, .person, .here, .watch, .forgetPlace, .undo: false
        }
    }

    /// Whether it is done at once for words that may have been said to somebody else: nothing comes of it, and nobody hears anything of the owner's.
    /// "Yarın ne var" may be what a visitor asks him.
    public var needsNoCall: Bool { changesNothing && isHarmless }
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

/// Which alarms or timers are meant.
public enum Silenced: Equatable, Sendable {
    /// Nil: the only one there is.
    case alarm(Time?)
    /// "okul alarmı"
    case named(String)
    case everyAlarm, timers

    public struct Time: Equatable, Sendable {
        public let hour: Int
        public let minute: Int
        /// Seven was said, which can be in the evening, too.
        public let isOpen: Bool
        /// Midnight of the day, if one was said.
        public let day: Date?
    }
}

/// An alarm that waits, as far as it matters for who is meant.
public struct WaitingAlarm: Equatable, Sendable {
    public let id: UUID
    public let hour: Int
    public let minute: Int
    /// Midnight of the day it rings on. Nil if it comes back every week.
    public let day: Date?
    public let name: String

    public init(id: UUID, name: String, hour: Int, minute: Int, day: Date?) {
        self.id = id
        self.name = name
        self.hour = hour
        self.minute = minute
        self.day = day
    }
}

extension Silenced {
    /// Whom the owner means. Nobody if that is not clear: the wrong alarm would be missed in the morning.
    public func choose(from alarms: [WaitingAlarm]) -> [WaitingAlarm] {
        switch self {
        case .timers: return []
        case .everyAlarm: return alarms
        case .alarm(nil): return alarms.count == 1 ? alarms : []
        case let .named(name):
            let wanted = words(in: name).map(\.plain)
            let found = alarms.filter { alarm in
                let called = words(in: alarm.name).map(\.plain)
                return !called.isEmpty && wanted.allSatisfy { word in called.contains { $0.hasPrefix(word) || word.hasPrefix($0) } }
            }
            return found.count == 1 ? found : []
        case let .alarm(time?):
            let fitting = { (hour: Int) in alarms.filter { $0.hour == hour && $0.minute == time.minute && (time.day == nil || time.day == $0.day) } }
            let found = fitting(time.hour)
            return found.isEmpty && time.isOpen ? fitting((time.hour + 12) % 24) : found
        }
    }
}

/// What the phone knows about itself.
public enum Fact: String, Equatable, Sendable {
    case time, date, battery, version, storage, loudness
}
