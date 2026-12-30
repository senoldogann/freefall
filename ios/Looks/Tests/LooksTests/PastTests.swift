import Foundation
import Testing

@testable import Looks

@Suite("The page Geçmiş")
struct PastTests {
    private static let calendar = {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "Europe/Istanbul") ?? .gmt
        return calendar
    }()

    private static func moment(_ year: Int, _ month: Int, _ day: Int, _ hour: Int) -> Date {
        calendar.date(from: DateComponents(year: year, month: month, day: day, hour: hour, minute: 5)) ?? .distantPast
    }

    private static let entries = [
        (moment(2026, 1, 2, 9), "Müziği aç", "Açtım."), (moment(2026, 1, 2, 0), "Açık eczaneler", "En yakını Çınar Eczanesi."), (moment(2026, 1, 1, 23), "saat kaç", "Saat 23.05."),
        (moment(2026, 1, 1, 8), "Hava nasıl", "Kar var."), (moment(2025, 12, 24, 20), "Alarm kur", "Kuruldu."),
    ].map { PastRequest(id: UUID(), request: $0.1, result: $0.2, hasWorked: true, date: $0.0, asker: nil, steps: 0) }

    private static func state(_ search: String) -> PastState { PastState(entries: entries, search: search, opened: nil, now: moment(2026, 1, 2, 10), isBusy: false) }

    @Test("requests stand under the day they were asked on, the latest first")
    func days() {
        let days = Self.state("").days(in: Self.calendar)
        #expect(days.map(\.name) == ["Bugün", "Dün", "24 Aralık 2025"])
        #expect(days.map { $0.entries.map(\.request) } == [["Müziği aç", "Açık eczaneler"], ["saat kaç", "Hava nasıl"], ["Alarm kur"]])
        #expect(PastState.name(of: Self.moment(2026, 12, 24, 1), now: Self.moment(2026, 12, 26, 1), in: Self.calendar) == "24 Aralık Perşembe")
        #expect(PastState.time(of: Self.moment(2026, 1, 1, 8), in: Self.calendar) == "08.05")
    }

    @Test("only what was done in three steps or more has a picture", arguments: [(0, false), (2, false), (3, true), (40, true)])
    func steps(count: Int, hasSteps: Bool) {
        #expect(PastRequest(id: UUID(), request: "deneme", result: "deneme", hasWorked: true, date: .distantPast, asker: nil, steps: count).hasSteps == hasSteps)
    }

    @Test("a word is found in the request and in the result, also without Turkish letters", arguments: [("muzigi", 1), ("cinar eczane", 1), ("AÇIK", 1), ("saat 23", 1), ("bisiklet", 0), ("  ", 5)])
    func search(words: String, count: Int) { #expect(Self.state(words).days(in: Self.calendar).flatMap(\.entries).count == count) }
}
