import Foundation
import Looks
import Reflex

/// Days and times as they are said in his language: in Turkish as before (`Turkish`), in English as the phone writes them where he lives.
struct Days {
    let calendar: Calendar

    private var turkish: Turkish { Turkish(calendar: calendar) }
    private var style: Date.FormatStyle {
        var gregorian = calendar.identifier == .gregorian ? calendar : Calendar(identifier: .gregorian)
        gregorian.timeZone = calendar.timeZone
        return Date.FormatStyle(locale: Language.now.locale, calendar: gregorian, timeZone: gregorian.timeZone)
    }

    /// "yarın", "cuma günü", "29 Aralık salı"; "tomorrow", "on Friday", "on Tuesday, December 29"
    func day(_ date: Date) -> String {
        guard Language.now == .english else { return turkish.day(date, now: .now) }
        let distance = calendar.dateComponents([.day], from: calendar.startOfDay(for: .now), to: calendar.startOfDay(for: date)).day ?? 0
        return switch distance {
        case 0: "today"
        case 1 where calendar.daysToTomorrow(.now) == 1: "tomorrow"
        case 1...6: "on \(date.formatted(style.weekday(.wide)))"
        default: "on \(date.formatted(style.weekday(.wide).month(.wide).day()))"
        }
    }

    /// 1 is Sunday. "hafta içi her gün", "salı ve cuma günleri"; "on weekdays", "every Tuesday and Friday"
    func days(_ days: Set<Int>) -> String {
        guard Language.now == .english else { return turkish.days(days) }
        switch days {
        case Set(1...7): return "every day"
        case [2, 3, 4, 5, 6]: return "on weekdays"
        case [1, 7]: return "on weekends"
        default:
            let names = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"]
            return "every " + days.sorted { ($0 + 5) % 7 < ($1 + 5) % 7 }.map { names[$0 - 1] }.formatted(.list(type: .and).locale(Language.now.locale))
        }
    }

    /// "07.00"; "7:00 AM"
    func time(_ date: Date) -> String { Language.now == .turkish ? turkish.time(date) : date.formatted(style.hour().minute()) }

    /// "07.00'de"; "at 7:00 AM"
    func at(_ date: Date) -> String { Language.now == .turkish ? turkish.at(date) : "at \(time(date))" }

    /// "24 Aralık 2026, perşembe"; "Thursday, December 24, 2026"
    func date(_ date: Date) -> String { Language.now == .turkish ? turkish.date(date) : date.formatted(style.weekday(.wide).month(.wide).day().year()) }

    /// "1 saat 20 dakika"; "1 hour, 20 minutes"
    static func duration(_ seconds: Int) -> String {
        Language.now == .turkish ? Turkish.duration(seconds) : Duration.seconds(seconds).formatted(.units(allowed: [.hours, .minutes, .seconds], width: .wide).locale(Language.now.locale))
    }

    /// A time that the engine or the Mac has written, "08:00": "08.00", and "8:00 AM" where the phone writes it like that.
    static func written(_ text: String) -> String {
        guard Language.now == .english else { return Turkish.dotted(text) }
        return text.replacing(/\b(\d{2}):(\d{2})\b/) { found in
            let time = Calendar.current.date(bySettingHour: Int(found.1) ?? 0, minute: Int(found.2) ?? 0, second: 0, of: .now)
            return time.map { Days(calendar: .current).time($0) } ?? String(found.0)
        }
    }
}

/// One thing in the calendar. It has no span if it lasts all day.
struct Appointment: Equatable {
    let title: String
    let span: Range<Date>?
}

extension Days {
    /// "09.55 Toplantı, 14.00 Dişçi": when each begins, of the first six, for whoever only wants to know what the day brings.
    func beginnings(of appointments: [Appointment]) -> String { list(appointments, most: 6) { time($0.lowerBound) } }

    /// "09.55–10.15 Toplantı": from when to when, for whoever plans around them. What began before this day or goes on after it fills the day to its edge.
    func spans(of appointments: [Appointment], on day: Range<Date>) -> String {
        list(appointments, most: 40) { span in
            "\(time(max(span.lowerBound, day.lowerBound)))–\(span.upperBound < day.upperBound ? time(span.upperBound) : said("24.00", "midnight"))"
        }
    }

    private func list(_ appointments: [Appointment], most: Int, _ when: (Range<Date>) -> String) -> String {
        let named = appointments.prefix(most).map { one in one.span.map { "\(when($0)) \(one.title)" } ?? said("tüm gün \(one.title)", "all day \(one.title)") }
        let left = appointments.count - named.count
        return named.joined(separator: ", ") + (left > 0 ? said(" ve \(left) şey daha", " and \(left) more") : "")
    }
}
