import Foundation

/// An order as the Mac writes it. Times are the clock on the wall, days of the week begin with 1 for Monday.
public struct WireOrder: Decodable, Equatable, Sendable {
    enum Kind: String, Decodable, CaseIterable { case alarm, timer, remind, event, agenda, weather, near, alarms, silence, visit, copy, fact, person, here, watch }

    /// What this app can be told, for a Mac that may know more.
    public static let kinds = Kind.allCases.map(\.rawValue)

    let kind: Kind
    let at: String?
    let end: String?
    let day: String?
    let days: [Int]?
    let seconds: Int?
    let text: String?
    let place: String?
    let links: [String]?

    /// Nil if something is missing.
    public func order(in calendar: Calendar) -> Order? {
        // 1 is Sunday for Apple
        let weekdays = Set((days ?? []).map { $0 % 7 + 1 })
        let time = at.flatMap { Self.date($0, "yyyy-MM-dd'T'HH:mm:ss", calendar) }
        switch kind {
        case .alarm: return time.map { .alarm(Order.Alarm(at: $0, days: weekdays, label: text ?? "")) }
        case .timer: return seconds.map { .timer(seconds: $0) }
        case .remind: return text.map { .reminder(title: $0, at: time, days: weekdays) }
        case .event:
            guard let text, let time else { return nil }
            return .event(title: text, start: time, end: end.flatMap { Self.date($0, "yyyy-MM-dd'T'HH:mm:ss", calendar) }, days: weekdays)
        case .agenda: return day.flatMap { Self.date($0, "yyyy-MM-dd", calendar) }.map { .agenda(day: $0) }
        case .alarms: return .alarms
        case .silence: return silenced(in: calendar).map { .silence($0) }
        case .visit: return links.map { .visit(links: $0, app: text ?? "") }
        case .copy: return text.map { .copy($0) }
        case .person: return text.map { .person($0) }
        case .here: return place.map { .here($0) }
        case .watch: return place.map { .watch($0) }
        case .near: return text.flatMap { $0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : .near($0) }
        case .fact: return text.flatMap(Fact.init(rawValue:)).map { .fact($0) }
        case .weather: return day.flatMap { Self.date($0, "yyyy-MM-dd", calendar) }.map { .weather(day: $0, place: place) }
        }
    }

    /// "alarms", "timers", or a time of the day.
    private func silenced(in calendar: Calendar) -> Silenced? {
        switch text {
        case "alarms": return .everyAlarm
        case "timers": return .timers
        case let time?:
            guard let date = Self.date(time, "HH:mm", calendar) else { return nil }
            return .alarm(.init(hour: calendar.component(.hour, from: date), minute: calendar.component(.minute, from: date), isOpen: false, day: nil))
        case nil: return nil
        }
    }

    private static func date(_ text: String, _ pattern: String, _ calendar: Calendar) -> Date? {
        let format = DateFormatter()
        format.calendar = calendar
        format.timeZone = calendar.timeZone
        format.locale = Locale(identifier: "en_US_POSIX")
        format.dateFormat = pattern
        return format.date(from: text)
    }
}
