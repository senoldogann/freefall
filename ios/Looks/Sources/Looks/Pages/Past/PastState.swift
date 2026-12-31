import Foundation

/// Something that was asked, and what came of it.
public struct PastRequest: Identifiable, Equatable, Sendable {
    public let id: UUID
    public let request: String
    public let result: String
    public let hasWorked: Bool
    public let date: Date
    /// The program that asked for it, if the owner did not. Such a one is not asked for again from here: that would make its words his.
    public let asker: String?
    /// How many steps were heard of it while the app was open. None where nobody kept them.
    public let steps: Int

    /// With fewer there is no picture worth a look.
    var hasSteps: Bool { steps >= 3 }

    public init(id: UUID, request: String, result: String, hasWorked: Bool, date: Date, asker: String?, steps: Int) {
        self.id = id
        self.request = request
        self.result = result
        self.hasWorked = hasWorked
        self.date = date
        self.asker = asker
        self.steps = steps
    }
}

/// All that the page "Geçmiş" shows, as a plain value.
public struct PastState: Equatable, Sendable {
    /// So many requests are kept.
    public static let most = 50

    /// The latest first.
    public var entries: [PastRequest]
    /// What the owner looks for. Empty shows everything.
    public var search: String
    /// The one that is unfolded.
    public var opened: PastRequest.ID?
    public var now: Date
    /// Whether something is being done right now, and nothing else can be asked for.
    public var isBusy: Bool

    public init(entries: [PastRequest], search: String, opened: PastRequest.ID?, now: Date, isBusy: Bool) {
        self.entries = entries
        self.search = search
        self.opened = opened
        self.now = now
        self.isBusy = isBusy
    }

    struct Day: Equatable, Identifiable {
        let start: Date
        let name: String
        let entries: [PastRequest]

        var id: Date { start }
    }

    /// What is found, by the day it was asked on, the latest day first.
    func days(in calendar: Calendar) -> [Day] {
        let days = Dictionary(grouping: found) { calendar.startOfDay(for: $0.date) }
        return days.keys.sorted(by: >).map { Day(start: $0, name: Self.name(of: $0, now: now, in: calendar), entries: days[$0] ?? []) }
    }

    private var found: [PastRequest] {
        let words = Finding.words(of: search)
        guard !words.isEmpty else { return entries }
        return entries.filter { entry in
            let text = Finding.plain("\(entry.asker ?? "") \(entry.request) \(entry.result)")
            return words.allSatisfy(text.contains)
        }
    }

    /// "Bugün", "Dün", "24 Aralık Perşembe", and in another year "24 Aralık 2025".
    static func name(of day: Date, now: Date, in calendar: Calendar) -> String {
        let distance = calendar.dateComponents([.day], from: calendar.startOfDay(for: day), to: calendar.startOfDay(for: now)).day
        if distance == 0 { return localized("Bugün") }
        if distance == 1 { return localized("Dün") }
        let isThisYear = calendar.isDate(day, equalTo: now, toGranularity: .year)
        guard Language.now == .turkish else { return day.formatted(isThisYear ? style(in: calendar).month(.wide).day().weekday(.wide) : style(in: calendar).month(.wide).day().year()) }
        return written(day, as: isThisYear ? dayOfThisYear : dayOfAnotherYear, in: calendar)
    }

    /// "09.38"
    static func time(of date: Date, in calendar: Calendar) -> String {
        Language.now == .turkish ? written(date, as: clock, in: calendar) : date.formatted(style(in: calendar).hour().minute())
    }

    private static func style(in calendar: Calendar) -> Date.FormatStyle { Date.FormatStyle(locale: Language.now.locale, calendar: calendar, timeZone: calendar.timeZone) }

    /// "HH.mm", "d MMMM EEEE" and "d MMMM yyyy"
    private static let clock: Date.FormatString = "\(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased)).\(minute: .twoDigits)"
    private static let dayOfThisYear: Date.FormatString = "\(day: .defaultDigits) \(month: .wide) \(weekday: .wide)"
    private static let dayOfAnotherYear: Date.FormatString = "\(day: .defaultDigits) \(month: .wide) \(year: .padded(4))"

    /// Not with a `DateFormatter`: one made for every row is slow, and Foundation keeps the one behind such a style, by zone and calendar.
    private static func written(_ date: Date, as pattern: Date.FormatString, in calendar: Calendar) -> String {
        date.formatted(.verbatim(pattern, locale: Language.turkish.locale, timeZone: calendar.timeZone, calendar: calendar))
    }
}

/// What the owner can do on the page.
@MainActor
public struct PastActions {
    /// Unfolds one, or folds it again.
    let toggle: (PastRequest) -> Void
    let again: (PastRequest) -> Void
    let copy: (PastRequest) -> Void
    let remove: (PastRequest) -> Void
    /// Shows how it was done.
    let steps: (PastRequest) -> Void

    public init(toggle: @escaping (PastRequest) -> Void, again: @escaping (PastRequest) -> Void, copy: @escaping (PastRequest) -> Void, remove: @escaping (PastRequest) -> Void, steps: @escaping (PastRequest) -> Void) {
        self.steps = steps
        self.toggle = toggle
        self.again = again
        self.copy = copy
        self.remove = remove
    }

    /// For a picture, which nobody can press.
    public static let none = PastActions(toggle: { _ in }, again: { _ in }, copy: { _ in }, remove: { _ in }, steps: { _ in })
}
