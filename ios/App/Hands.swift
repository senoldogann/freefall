import AlarmKit
import CoreLocation
import EventKit
import Looks
import Reflex
import SwiftUI
import WeatherKit

/// Does by itself what the phone needs no screen, no Mac and no model for.
@MainActor
final class Hands {
    enum Failure: Error, Equatable {
        /// The owner has not been asked yet, or said no.
        case notAllowed(Permission)
        case nothingToUndo
        case noPlace
        /// Apple does not give its weather to this app.
        case noWeather
    }

    private let events = EKEventStore()
    private let places = Places()
    private let calendar = Calendar.current
    private var turkish: Turkish { Turkish(calendar: calendar) }
    /// How to take back what was done for the last request, and what it was.
    private var last: [(name: String, undo: () throws -> Void)] = []
    /// The owner has asked for something new since.
    private var isOver = false

    /// What it cannot do today is work for the Mac from the first word on.
    func can(_ order: Order) -> Bool {
        if case .weather = order { !isWeatherRefused } else { true }
    }

    /// Returns what to tell the owner.
    func carryOut(_ order: Order) async throws -> String {
        switch order {
        case let .alarm(alarm): try await set(alarm)
        case let .timer(seconds): try await count(seconds)
        case let .reminder(title, date, days): try remind(title, date, days)
        case let .event(title, start, end, days): try note(title, start, end, days)
        case let .agenda(day): try agenda(day)
        case let .weather(day, place): try await weather(day, place)
        case let .fact(fact): tell(fact)
        case .undo: try undo()
        }
    }

    // MARK: alarms

    private func set(_ alarm: Order.Alarm) async throws -> String {
        try require(.alarms)
        let time = calendar.dateComponents([.hour, .minute], from: alarm.at)
        let week = [Locale.Weekday.sunday, .monday, .tuesday, .wednesday, .thursday, .friday, .saturday]
        let weekdays = week.enumerated().filter { alarm.days.contains($0.offset + 1) }.map(\.element)
        let schedule: AlarmKit.Alarm.Schedule = weekdays.isEmpty
            ? .fixed(alarm.at)
            : .relative(.init(time: .init(hour: time.hour ?? 0, minute: time.minute ?? 0), repeats: .weekly(weekdays)))
        let name = alarm.label.isEmpty ? "Alarm" : alarm.label
        let outfit = Wardrobe.outfit
        let snooze = AlarmButton(text: "Ertele", textColor: outfit.onKeyline, systemImageName: "zzz")
        let alert = AlarmPresentation.Alert(title: "\(name)", secondaryButton: snooze, secondaryButtonBehavior: .countdown)
        let waiting = AlarmPresentation.Countdown(title: "\(name)")
        let attributes = AlarmAttributes(presentation: AlarmPresentation(alert: alert, countdown: waiting), metadata: AlarmNote(isTimer: false, outfit: outfit), tintColor: outfit.keyline)
        let nineMinutes = AlarmKit.Alarm.CountdownDuration(preAlert: nil, postAlert: 9 * 60)
        let id = UUID()
        _ = try await AlarmManager.shared.schedule(id: id, configuration: .init(countdownDuration: nineMinutes, schedule: schedule, attributes: attributes))
        remember("alarm") { try AlarmManager.shared.cancel(id: id) }
        let subject = alarm.label.isEmpty ? "Alarm" : "\(alarm.label) alarmı"
        return "\(subject) \(alarm.days.isEmpty ? turkish.day(alarm.at, now: .now) : turkish.days(alarm.days)) \(turkish.at(alarm.at)) çalacak."
    }

    private func count(_ seconds: Int) async throws -> String {
        try require(.alarms)
        let length = Turkish.duration(seconds)
        let outfit = Wardrobe.outfit
        let alert = AlarmPresentation.Alert(title: "\(length) doldu")
        let countdown = AlarmPresentation.Countdown(title: "\(length)", pauseButton: AlarmButton(text: "Duraklat", textColor: outfit.onKeyline, systemImageName: "pause.fill"))
        let paused = AlarmPresentation.Paused(title: "Duraklatıldı", resumeButton: AlarmButton(text: "Devam", textColor: outfit.onKeyline, systemImageName: "play.fill"))
        let attributes = AlarmAttributes(presentation: AlarmPresentation(alert: alert, countdown: countdown, paused: paused), metadata: AlarmNote(isTimer: true, outfit: outfit), tintColor: outfit.keyline)
        let id = UUID()
        _ = try await AlarmManager.shared.schedule(id: id, configuration: .timer(duration: TimeInterval(seconds), attributes: attributes))
        remember("sayaç") { try AlarmManager.shared.cancel(id: id) }
        return "\(length) başladı."
    }

    // MARK: calendar and reminders

    private func remind(_ title: String, _ date: Date?, _ days: Set<Int>) throws -> String {
        try require(.reminders)
        let reminder = EKReminder(eventStore: events)
        reminder.title = title
        reminder.calendar = events.defaultCalendarForNewReminders()
        if let date {
            reminder.dueDateComponents = calendar.dateComponents([.year, .month, .day, .hour, .minute], from: date)
            reminder.addAlarm(EKAlarm(absoluteDate: date))
            reminder.recurrenceRules = Self.weekly(days)
        }
        try events.save(reminder, commit: true)
        remember("\"\(title)\"") { [events] in try events.remove(reminder, commit: true) }
        guard let date else { return "\"\(title)\" listene eklendi." }
        return "\"\(title)\", \(days.isEmpty ? turkish.day(date, now: .now) : turkish.days(days)) \(turkish.at(date)) hatırlatacağım."
    }

    private func note(_ title: String, _ start: Date, _ end: Date?, _ days: Set<Int>) throws -> String {
        try require(.calendar)
        let event = EKEvent(eventStore: events)
        event.title = title
        event.calendar = events.defaultCalendarForNewEvents
        event.startDate = start
        event.endDate = end ?? start.addingTimeInterval(60 * 60)
        event.recurrenceRules = Self.weekly(days)
        try events.save(event, span: .thisEvent, commit: true)
        remember("\"\(title)\"") { [events] in try events.remove(event, span: .futureEvents, commit: true) }
        return "\(title) takvimde: \(days.isEmpty ? turkish.day(start, now: .now) : turkish.days(days)) \(turkish.time(start))."
    }

    private static func weekly(_ days: Set<Int>) -> [EKRecurrenceRule]? {
        let weekdays = days.sorted().compactMap { EKWeekday(rawValue: $0) }.map { EKRecurrenceDayOfWeek($0) }
        guard !weekdays.isEmpty else { return nil }
        return [EKRecurrenceRule(recurrenceWith: .weekly, interval: 1, daysOfTheWeek: weekdays, daysOfTheMonth: nil, monthsOfTheYear: nil, weeksOfTheYear: nil, daysOfTheYear: nil, setPositions: nil, end: nil)]
    }

    private func agenda(_ day: Date) throws -> String {
        try require(.calendar)
        let start = calendar.startOfDay(for: day)
        let end = calendar.date(byAdding: .day, value: 1, to: start) ?? start
        let found = events.events(matching: events.predicateForEvents(withStart: start, end: end, calendars: nil)).sorted { $0.startDate < $1.startDate }
        // today only what is still to come
        let coming = found.filter { $0.isAllDay || $0.endDate > .now }
        let name = turkish.day(day, now: .now)
        let capital = name.prefix(1).uppercased(with: Locale(identifier: "tr_TR")) + name.dropFirst()
        guard !coming.isEmpty else { return found.isEmpty ? "\(capital) takvimin boş." : "\(capital) başka bir şey kalmadı." }
        let list = coming.prefix(6).map { $0.isAllDay ? "tüm gün \($0.title ?? "")" : "\(turkish.time($0.startDate)) \($0.title ?? "")" }
        let more = coming.count > list.count ? " ve \(coming.count - list.count) şey daha" : ""
        return "\(capital): \(list.joined(separator: ", "))\(more)."
    }

    // MARK: weather

    private static let refusedKey = "weatherRefused"

    /// Apple gives its weather only to apps that are signed up for it, and takes up to ten seconds to say no. Once it has, the
    /// weather is looked up in Apple's own app for the rest of the day.
    private var isWeatherRefused: Bool { (UserDefaults.standard.object(forKey: Self.refusedKey) as? Date).map(calendar.isDateInToday) ?? false }

    private func weather(_ day: Date, _ name: String?) async throws -> String {
        guard !isWeatherRefused else { throw Failure.noWeather }
        let place = try await places.find(name)
        let now: CurrentWeather, days: Forecast<DayWeather>
        do {
            (now, days) = try await WeatherService.shared.weather(for: place.location, including: .current, .daily)
        } catch let error as NSError where error.domain.contains("WDSJWTAuthenticator") {
            UserDefaults.standard.set(Date.now, forKey: Self.refusedKey)
            throw error
        }
        guard let forecast = days.forecast.first(where: { calendar.isDate($0.date, inSameDayAs: day) }) else { throw Failure.noPlace }
        let degrees = { (temperature: Measurement<UnitTemperature>) in "\(Int(temperature.converted(to: .celsius).value.rounded()))°" }
        let when = turkish.day(day, now: .now)
        let place_ = place.name.map { "\($0): " } ?? ""
        let rain = forecast.precipitationChance >= 0.3 ? ", yağış ihtimali %\(Int((forecast.precipitationChance * 100).rounded()))" : ""
        let present = calendar.isDateInToday(day) ? "şu an \(degrees(now.temperature)) ve \(now.condition.description.lowercased(with: Locale(identifier: "tr_TR"))), " : ""
        let sky = calendar.isDateInToday(day) ? "" : "\(forecast.condition.description.lowercased(with: Locale(identifier: "tr_TR"))), "
        return "\(place_)\(when) \(present)\(sky)en yüksek \(degrees(forecast.highTemperature)), en düşük \(degrees(forecast.lowTemperature))\(rain)."
    }

    // MARK: the phone itself

    private func tell(_ fact: Fact) -> String {
        switch fact {
        case .time: return "Saat \(turkish.time(.now))."
        case .date: return "Bugün \(turkish.date(.now))."
        case .version: return "iOS \(UIDevice.current.systemVersion)."
        case .battery:
            UIDevice.current.isBatteryMonitoringEnabled = true
            let isCharging = UIDevice.current.batteryState == .charging
            // iOS tells apps the level in steps of five
            return "Pilin yaklaşık %\(Int((UIDevice.current.batteryLevel * 100).rounded()))\(isCharging ? ", şarj oluyor" : "")."
        case .storage:
            let free = try? URL.homeDirectory.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey]).volumeAvailableCapacityForImportantUsage
            return "\((free ?? 0) / 1_000_000_000) GB boş yerin var."
        }
    }

    /// Call with every new request. One request can be for many things, and they are taken back together.
    func beginRequest() { isOver = true }

    private func remember(_ name: String, undo: @escaping () throws -> Void) {
        if isOver { last = [] }
        isOver = false
        last.append((name, undo))
    }

    private func undo() throws -> String {
        guard !last.isEmpty else { throw Failure.nothingToUndo }
        let names = last.map(\.name)
        while let step = last.last {
            try step.undo()
            last.removeLast()
        }
        return "Geri aldım: \(names.formatted(.list(type: .and).locale(Locale(identifier: "tr_TR"))))."
    }

    // MARK: permissions

    private func require(_ permission: Permission) throws {
        guard permission.isGiven else { throw Failure.notAllowed(permission) }
    }

    /// Asks the owner, which iOS does only while the app is in front, and only once.
    func ask(for permission: Permission) async {
        switch permission {
        case .calendar: _ = try? await events.requestFullAccessToEvents()
        case .reminders: _ = try? await events.requestFullAccessToReminders()
        case .alarms: _ = try? await AlarmManager.shared.requestAuthorization()
        case .place: await places.ask()
        }
    }
}

/// What the owner can allow Freefall to do by itself.
enum Permission: CaseIterable, Identifiable {
    case alarms, calendar, reminders, place

    var id: Self { self }

    var title: LocalizedStringResource {
        switch self {
        case .alarms: "Alarm ve sayaç"
        case .calendar: "Takvim"
        case .reminders: "Anımsatıcılar"
        case .place: "Bulunduğun yerin havası"
        }
    }

    var glyph: Glyph {
        switch self {
        case .alarms: .alarm
        case .calendar: .calendar
        case .reminders: .list
        case .place: .weather
        }
    }

    @MainActor var isGiven: Bool {
        switch self {
        case .alarms: AlarmManager.shared.authorizationState == .authorized
        case .calendar: EKEventStore.authorizationStatus(for: .event) == .fullAccess
        case .reminders: EKEventStore.authorizationStatus(for: .reminder) == .fullAccess
        case .place: [.authorizedWhenInUse, .authorizedAlways].contains(CLLocationManager().authorizationStatus)
        }
    }

    /// Whether iOS would still show its question.
    @MainActor var canBeAsked: Bool {
        switch self {
        case .alarms: AlarmManager.shared.authorizationState == .notDetermined
        case .calendar: EKEventStore.authorizationStatus(for: .event) == .notDetermined
        case .reminders: EKEventStore.authorizationStatus(for: .reminder) == .notDetermined
        case .place: CLLocationManager().authorizationStatus == .notDetermined
        }
    }
}
