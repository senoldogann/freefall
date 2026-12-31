import AlarmKit
import Contacts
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
        /// None of the alarms that were set here is meant. It may be one of the app Saat, which no other app can read.
        case notOurs
        case noPlace
        /// He lets this app know only roughly where he is.
        case onlyRoughly
        /// iOS does not count this app as being used, so it does not say where he is.
        case notInUse
        /// Apple does not give its weather to this app.
        case noWeather
    }

    /// Who is told what came of an order.
    enum Hearer {
        /// He hears it in passing.
        case owner
        /// Whoever thinks for him goes on with it.
        case thinker
    }

    private let events = EKEventStore()
    let places: Places
    let arrivals: Arrivals
    private let volume = Volume()
    private let rates = Rates()
    let people: KnownPeople
    let visits: Visits
    /// The app lives for days, and he may be in another time zone by then.
    private let calendar = Calendar.autoupdatingCurrent
    private var days: Days { Days(calendar: calendar) }
    /// How to take back what was done for the last request, and what it was.
    private var last: [(name: String, undo: () async throws -> Void)] = []
    /// The owner has asked for something new since.
    private var isOver = false

    init() {
        places = Places()
        arrivals = Arrivals(places: places)
        people = KnownPeople()
        visits = Visits(people: people)
    }

    /// What it cannot do is work for the Mac from the first word on.
    func can(_ order: Order) -> Bool {
        switch order {
        case .weather: !isWeatherRefused
        case .silence(.timers): (try? AlarmManager.shared.alarms.contains(where: isTimer)) ?? false
        case let .silence(which): (try? !meant(by: which).isEmpty) ?? false
        case .alarms: (try? !alarms().isEmpty) ?? false
        default: true
        }
    }

    /// Returns what to tell him or whoever thinks for him.
    func carryOut(_ order: Order, for hearer: Hearer) async throws -> String {
        switch order {
        case let .alarm(alarm): try await set(alarm)
        case let .timer(seconds): try await count(seconds)
        case let .reminder(title, date, days): try remind(title, date, days)
        case let .event(title, start, end, days): try note(title, start, end, days)
        case let .agenda(day): try agenda(day, for: hearer)
        case let .weather(day, place): try await weather(day, place)
        case let .near(word): try await places.near(word)
        case let .fact(fact): tell(fact)
        case let .answer(answer): answer
        case let .exchange(exchange): try await rates.answer(exchange)
        case let .chance(chance): decide(chance)
        case let .loudness(loudness): try await set(loudness)
        case .alarms: try listAlarms()
        case let .silence(which): try silence(which)
        case let .visit(links, app): try await visits.go(to: links, in: app)
        case let .copy(text): copy(text)
        case let .person(name): try await people.meet(name).title
        case let .here(place): try await arrivals.remember(place)
        case let .watch(place): try await watching(place)
        case let .forgetPlace(place): try await arrivals.forgetAsked(place)
        case .undo: try await undo()
        }
    }

    /// The Mac or the engine only has to hear that it can be done; what the owner is told is that something was planned.
    private func watching(_ place: String) async throws -> String {
        try await arrivals.prepare(place)
        return ""
    }

    private func copy(_ text: String) -> String {
        UIPasteboard.general.string = text
        return localized("Kopyaladım.")
    }

    // MARK: alarms

    /// Sunday first, as the numbers of a day of the week count.
    private static let week: [Locale.Weekday] = [.sunday, .monday, .tuesday, .wednesday, .thursday, .friday, .saturday]

    private func set(_ alarm: Order.Alarm) async throws -> String {
        try require(.alarms)
        let time = calendar.dateComponents([.hour, .minute], from: alarm.at)
        let weekdays = Self.week.enumerated().filter { alarm.days.contains($0.offset + 1) }.map(\.element)
        let schedule: AlarmKit.Alarm.Schedule = weekdays.isEmpty
            ? .fixed(alarm.at)
            : .relative(.init(time: .init(hour: time.hour ?? 0, minute: time.minute ?? 0), repeats: .weekly(weekdays)))
        let name = alarm.label.isEmpty ? localized("Alarm") : alarm.label
        let outfit = Wardrobe.outfit
        let snooze = AlarmButton(text: "\(localized("Ertele"))", textColor: outfit.onKeyline, systemImageName: "zzz")
        let alert = AlarmPresentation.Alert(title: "\(name)", secondaryButton: snooze, secondaryButtonBehavior: .countdown)
        let waiting = AlarmPresentation.Countdown(title: "\(name)")
        let attributes = AlarmAttributes(presentation: AlarmPresentation(alert: alert, countdown: waiting), metadata: AlarmNote(isTimer: false, outfit: outfit), tintColor: outfit.keyline)
        let nineMinutes = AlarmKit.Alarm.CountdownDuration(preAlert: nil, postAlert: 9 * 60)
        let id = UUID()
        _ = try await AlarmManager.shared.schedule(id: id, configuration: .init(countdownDuration: nineMinutes, schedule: schedule, attributes: attributes))
        names[id.uuidString] = alarm.label
        remember(localized("alarm")) { try AlarmManager.shared.cancel(id: id) }
        let day = alarm.days.isEmpty ? days.day(alarm.at) : days.days(alarm.days)
        return said(
            "\(alarm.label.isEmpty ? "Alarm" : "\(alarm.label) alarmı") \(day) \(days.at(alarm.at)) çalacak.",
            "\(alarm.label.isEmpty ? "Your alarm" : "The alarm “\(alarm.label)”") rings \(day) \(days.at(alarm.at))."
        )
    }

    private func count(_ seconds: Int) async throws -> String {
        try require(.alarms)
        let length = Days.duration(seconds)
        let outfit = Wardrobe.outfit
        let alert = AlarmPresentation.Alert(title: "\(localized("\(length) doldu"))")
        let countdown = AlarmPresentation.Countdown(title: "\(length)", pauseButton: AlarmButton(text: "\(localized("Duraklat"))", textColor: outfit.onKeyline, systemImageName: "pause.fill"))
        let paused = AlarmPresentation.Paused(title: "\(localized("Duraklatıldı"))", resumeButton: AlarmButton(text: "\(localized("Devam"))", textColor: outfit.onKeyline, systemImageName: "play.fill"))
        let attributes = AlarmAttributes(presentation: AlarmPresentation(alert: alert, countdown: countdown, paused: paused), metadata: AlarmNote(isTimer: true, outfit: outfit), tintColor: outfit.keyline)
        let id = UUID()
        _ = try await AlarmManager.shared.schedule(id: id, configuration: .timer(duration: TimeInterval(seconds), attributes: attributes))
        remember(localized("sayaç")) { try AlarmManager.shared.cancel(id: id) }
        return said("\(length) başladı.", "Your timer is running: \(length).")
    }

    /// What the alarms are called, which iOS does not tell again.
    private var names: [String: String] {
        get { UserDefaults.standard.dictionary(forKey: "alarmNames") as? [String: String] ?? [:] }
        set { UserDefaults.standard.set(newValue, forKey: "alarmNames") }
    }

    /// Those that were set here and have not rung yet, the next one first. The ones of the app Saat no other app can read.
    func alarms() throws -> [SetAlarm] {
        let known = names
        let set = try AlarmManager.shared.alarms.compactMap { alarm -> SetAlarm? in
            let name = known[alarm.id.uuidString] ?? ""
            switch alarm.schedule {
            case let .fixed(date): return SetAlarm(id: alarm.id, alarm: .init(at: date, days: [], label: name))
            case let .relative(relative):
                guard case let .weekly(weekdays) = relative.repeats else { return nil }
                let days = Set(weekdays.compactMap { Self.week.firstIndex(of: $0) }.map { $0 + 1 })
                let next = days.compactMap { calendar.nextDate(after: .now, matching: DateComponents(hour: relative.time.hour, minute: relative.time.minute, weekday: $0), matchingPolicy: .nextTime) }.min()
                return next.map { SetAlarm(id: alarm.id, alarm: .init(at: $0, days: days, label: name)) }
            case nil: return nil
            @unknown default: return nil
            }
        }
        return set.sorted { $0.alarm.at < $1.alarm.at }
    }

    private func isTimer(_ alarm: AlarmKit.Alarm) -> Bool { alarm.schedule == nil }

    /// "yarın 07.00", "hafta içi her gün 08.30"
    func when(_ alarm: Order.Alarm) -> String { "\(alarm.days.isEmpty ? days.day(alarm.at) : days.days(alarm.days)) \(days.time(alarm.at))" }

    private func listAlarms() throws -> String {
        let list = try alarms().map { when($0.alarm) + ($0.alarm.label.isEmpty ? "" : " \($0.alarm.label)") }
        guard !list.isEmpty else { throw Failure.notOurs }
        let all = list.joined(separator: ", ")
        return said(
            "Kurduğum \(list.count == 1 ? "alarm" : "\(list.count) alarm"): \(all). Saat uygulamasındakileri göremiyorum.",
            "I set \(list.count == 1 ? "one alarm" : "\(list.count) alarms"): \(all). I can't see the ones in the Clock app."
        )
    }

    private func silence(_ which: Silenced) throws -> String {
        if which == .timers {
            let timers = try AlarmManager.shared.alarms.filter(isTimer)
            guard !timers.isEmpty else { throw Failure.notOurs }
            for timer in timers { try AlarmManager.shared.cancel(id: timer.id) }
            return timers.count == 1 ? localized("Sayacı durdurdum.") : localized("\(timers.count) sayacı durdurdum.")
        }
        let chosen = try meant(by: which)
        guard let first = chosen.first else { throw Failure.notOurs }
        for one in chosen { try silence(one) }
        guard chosen.count == 1 else { return said("\(chosen.count) alarmı sildim.", "I deleted \(chosen.count) alarms.") }
        return said("\(when(first.alarm).capitalizedFirst) alarmını sildim.", "I deleted the alarm for \(when(first.alarm)).")
    }

    private func meant(by which: Silenced) throws -> [SetAlarm] {
        let all = try alarms()
        let waiting = all.map { one in
            WaitingAlarm(id: one.id, name: one.alarm.label, hour: calendar.component(.hour, from: one.alarm.at), minute: calendar.component(.minute, from: one.alarm.at), day: one.alarm.days.isEmpty ? calendar.startOfDay(for: one.alarm.at) : nil)
        }
        let meant = Set(which.choose(from: waiting).map(\.id))
        return all.filter { meant.contains($0.id) }
    }

    /// Taken back, it is set again.
    func silence(_ one: SetAlarm) throws {
        try AlarmManager.shared.cancel(id: one.id)
        names[one.id.uuidString] = nil
        remember(localized("silinen alarm")) { [weak self] in _ = try await self?.set(one.alarm) }
    }

    // MARK: calendar and reminders

    private func remind(_ title: String, _ date: Date?, _ weekdays: Set<Int>) throws -> String {
        try require(.reminders)
        let reminder = EKReminder(eventStore: events)
        reminder.title = title
        reminder.calendar = events.defaultCalendarForNewReminders()
        if let date {
            reminder.dueDateComponents = calendar.dateComponents([.year, .month, .day, .hour, .minute], from: date)
            reminder.addAlarm(EKAlarm(absoluteDate: date))
            reminder.recurrenceRules = Self.weekly(weekdays)
        }
        try events.save(reminder, commit: true)
        remember("\"\(title)\"") { [events] in try events.remove(reminder, commit: true) }
        guard let date else { return said("\"\(title)\" listene eklendi.", "“\(title)” is on your list.") }
        let day = weekdays.isEmpty ? days.day(date) : days.days(weekdays)
        return said("\"\(title)\", \(day) \(days.at(date)) hatırlatacağım.", "“\(title)”: I'll remind you \(day) \(days.at(date)).")
    }

    private func note(_ title: String, _ start: Date, _ end: Date?, _ weekdays: Set<Int>) throws -> String {
        try require(.calendar)
        let event = EKEvent(eventStore: events)
        event.title = title
        event.calendar = events.defaultCalendarForNewEvents
        event.startDate = start
        event.endDate = end ?? start.addingTimeInterval(60 * 60)
        event.recurrenceRules = Self.weekly(weekdays)
        try events.save(event, span: .thisEvent, commit: true)
        remember("\"\(title)\"") { [events] in try events.remove(event, span: .futureEvents, commit: true) }
        let day = weekdays.isEmpty ? days.day(start) : days.days(weekdays)
        return said("\(title) takvimde: \(day) \(days.time(start)).", "“\(title)” is in your calendar: \(day) \(days.time(start)).")
    }

    private static func weekly(_ days: Set<Int>) -> [EKRecurrenceRule]? {
        let weekdays = days.sorted().compactMap { EKWeekday(rawValue: $0) }.map { EKRecurrenceDayOfWeek($0) }
        guard !weekdays.isEmpty else { return nil }
        return [EKRecurrenceRule(recurrenceWith: .weekly, interval: 1, daysOfTheWeek: weekdays, daysOfTheMonth: nil, monthsOfTheYear: nil, weeksOfTheYear: nil, daysOfTheYear: nil, setPositions: nil, end: nil)]
    }

    private func agenda(_ day: Date, for hearer: Hearer) throws -> String {
        try require(.calendar)
        let start = calendar.startOfDay(for: day)
        let end = calendar.date(byAdding: .day, value: 1, to: start) ?? start
        let found = events.events(matching: events.predicateForEvents(withStart: start, end: end, calendars: nil)).sorted { $0.startDate < $1.startDate }
        // today only what is still to come
        let coming = found.filter { $0.isAllDay || $0.endDate > .now }
        let capital = days.day(day).capitalizedFirst
        guard !coming.isEmpty else { return found.isEmpty ? said("\(capital) takvimin boş.", "\(capital): your calendar is empty.") : said("\(capital) başka bir şey kalmadı.", "\(capital): nothing else is left.") }
        let appointments = coming.map { Appointment(title: $0.title ?? "", span: $0.isAllDay ? nil : $0.startDate..<max($0.startDate, $0.endDate)) }
        let list = switch hearer {
        case .owner: days.beginnings(of: appointments)
        case .thinker: days.spans(of: appointments, on: start..<end)
        }
        return "\(capital): \(list)."
    }

    // MARK: weather

    private static let refusedKey = "weatherRefused"

    /// Apple gives its weather only to apps that are signed up for it, and takes up to ten seconds to say no. Once it has, the
    /// weather is looked up in Apple's own app for the rest of the day. A build without it knows the answer without asking.
    private var isWeatherRefused: Bool { !Build.hasWeather || (UserDefaults.standard.object(forKey: Self.refusedKey) as? Date).map(calendar.isDateInToday) ?? false }

    private func weather(_ day: Date, _ name: String?) async throws -> String {
        guard !isWeatherRefused else { throw Failure.noWeather }
        let place = try await places.find(name)
        let now: CurrentWeather, forecasts: Forecast<DayWeather>
        do {
            (now, forecasts) = try await WeatherService.shared.weather(for: place.location, including: .current, .daily)
        } catch let error as NSError where error.domain.contains("WDSJWTAuthenticator") {
            UserDefaults.standard.set(Date.now, forKey: Self.refusedKey)
            throw error
        }
        guard let forecast = forecasts.forecast.first(where: { calendar.isDate($0.date, inSameDayAs: day) }) else { throw Failure.noPlace }
        let locale = Language.now.locale
        let unit: UnitTemperature = Language.now == .english && locale.measurementSystem == .us ? .fahrenheit : .celsius
        let degrees = { (temperature: Measurement<UnitTemperature>) in "\(Int(temperature.converted(to: unit).value.rounded()))°" }
        let when = days.day(day)
        let place_ = place.name.map { "\($0): " } ?? ""
        let chance = Int((forecast.precipitationChance * 100).rounded())
        let rain = forecast.precipitationChance >= 0.3 ? said(", yağış ihtimali %\(chance)", ", \(chance)% chance of rain or snow") : ""
        let isToday = calendar.isDateInToday(day)
        let sky = (isToday ? now.condition : forecast.condition).description.lowercased(with: locale)
        let present = isToday ? said("şu an \(degrees(now.temperature)) ve \(sky), ", "\(degrees(now.temperature)) and \(sky) now, ") : "\(sky), "
        let (high, low) = (degrees(forecast.highTemperature), degrees(forecast.lowTemperature))
        return place_ + said("\(when) \(present)en yüksek \(high), en düşük \(low)\(rain).", "\(when), \(present)high \(high), low \(low)\(rain).")
    }

    // MARK: the phone itself

    private func set(_ loudness: Loudness) async throws -> String {
        let before = volume.now
        // whoever says "louder" wants to notice it
        let nudge: Float = 3 / 16
        let (level, said): (Float, String) = switch loudness {
        case .up: (min(before + nudge, 1), localized("Sesi açtım."))
        case .down: (max(before - nudge, 0), localized("Sesi kıstım."))
        case .percent(0): (0, localized("Sesi kapattım."))
        case let .percent(percent): (Float(percent) / 100, localized("Ses yüzde \(percent)."))
        }
        try await volume.set(level)
        remember(localized("ses")) { [volume] in try await volume.set(before) }
        return said
    }

    private func tell(_ fact: Fact) -> String {
        switch fact {
        case .time: return said("Saat \(days.time(.now)).", "It's \(days.time(.now)).")
        case .date: return said("Bugün \(days.date(.now)).", "Today is \(days.date(.now)).")
        case .version: return "iOS \(UIDevice.current.systemVersion)."
        case .loudness: return localized("Ses yüzde \(Int((volume.now * 100).rounded())).")
        case .battery:
            UIDevice.current.isBatteryMonitoringEnabled = true
            let isCharging = UIDevice.current.batteryState == .charging
            // iOS tells apps the level in steps of five
            let percent = Int((UIDevice.current.batteryLevel * 100).rounded())
            return said("Pilin yaklaşık %\(percent)\(isCharging ? ", şarj oluyor" : "").", "Your battery is at about \(percent)%\(isCharging ? " and charging" : "").")
        case .storage:
            let free = try? URL.homeDirectory.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey]).volumeAvailableCapacityForImportantUsage
            return said("\((free ?? 0) / 1_000_000_000) GB boş yerin var.", "You have \((free ?? 0) / 1_000_000_000) GB free.")
        }
    }

    private func decide(_ chance: Chance) -> String {
        switch chance {
        case .coin: Bool.random() ? said("Yazı.", "Tails.") : said("Tura.", "Heads.")
        case .dice: rolled(Int.random(in: 1...6))
        case let .number(range): "\(Int.random(in: range))."
        }
    }

    private func rolled(_ number: Int) -> String { said("\(number) geldi.", "It's a \(number).") }

    /// Call with every new request. One request can be for many things, and they are taken back together.
    func beginRequest() { isOver = true }

    /// The last request did something that can be taken back. False once the next one has begun.
    var hasJustDone: Bool { !last.isEmpty && !isOver }

    private func remember(_ name: String, undo: @escaping () async throws -> Void) {
        if isOver { last = [] }
        isOver = false
        last.append((name, undo))
    }

    private func undo() async throws -> String {
        guard !last.isEmpty else { throw Failure.nothingToUndo }
        let names = last.map(\.name)
        // setting a silenced alarm again is remembered, too: whoever says it twice has it silenced once more
        var steps = last
        last = []
        while let step = steps.popLast() {
            do { try await step.undo() } catch {
                last = steps + [step]
                throw error
            }
        }
        let all = names.formatted(.list(type: .and).locale(Language.now.locale))
        return said("Geri aldım: \(all).", "I took back: \(all).")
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
        case .contacts: _ = try? await CNContactStore().requestAccess(for: .contacts)
        }
    }
}

/// An alarm that was set here, under the number iOS knows it by.
struct SetAlarm: Identifiable {
    let id: UUID
    let alarm: Order.Alarm
}

extension String {
    var capitalizedFirst: String { prefix(1).uppercased(with: Language.now.locale) + dropFirst() }
}

/// What the owner can allow Freefall to do by itself.
enum Permission: CaseIterable {
    case alarms, calendar, reminders, place, contacts

    var title: String {
        switch self {
        case .alarms: localized("Alarm ve sayaç")
        case .calendar: localized("Takvim")
        case .reminders: localized("Anımsatıcılar")
        case .place: localized("Bulunduğun yer")
        case .contacts: localized("Kişilerin adları")
        }
    }

    var glyph: Glyph {
        switch self {
        case .alarms: .alarm
        case .calendar: .calendar
        case .reminders: .list
        case .place: .weather
        case .contacts: .person
        }
    }

    @MainActor var isGiven: Bool {
        switch self {
        case .alarms: AlarmManager.shared.authorizationState == .authorized
        case .calendar: EKEventStore.authorizationStatus(for: .event) == .fullAccess
        case .reminders: EKEventStore.authorizationStatus(for: .reminder) == .fullAccess
        case .place: [.authorizedWhenInUse, .authorizedAlways].contains(CLLocationManager().authorizationStatus)
        case .contacts: KnownPeople.isAllowed
        }
    }

    /// Whether iOS would still show its question.
    @MainActor var canBeAsked: Bool {
        switch self {
        case .alarms: AlarmManager.shared.authorizationState == .notDetermined
        case .calendar: EKEventStore.authorizationStatus(for: .event) == .notDetermined
        case .reminders: EKEventStore.authorizationStatus(for: .reminder) == .notDetermined
        case .place: CLLocationManager().authorizationStatus == .notDetermined
        case .contacts: CNContactStore.authorizationStatus(for: .contacts) == .notDetermined
        }
    }
}
