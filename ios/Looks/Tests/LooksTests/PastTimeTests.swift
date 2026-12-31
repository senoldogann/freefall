import Foundation
import Testing

@testable import Looks

@Suite("Times and days in the history")
struct PastTimeTests {
    private static let zones = ["GMT", "Europe/Istanbul", "America/New_York", "Asia/Kathmandu", "Australia/Lord_Howe"]

    /// Midnight, noon, both sides of the hour that New York skips and of the one it lives twice, and a year before all that.
    private static let moments = [
        "2026-01-01T00:00:00Z", "2026-01-01T12:00:00Z", "2026-03-08T06:59:59Z", "2026-03-08T07:00:00Z",
        "2026-11-01T05:59:59Z", "2026-11-01T06:00:00Z", "2026-12-31T23:59:59Z", "2025-06-15T21:05:00Z",
    ].compactMap { try? Date($0, strategy: .iso8601) }

    private static func calendar(_ identifier: Calendar.Identifier, _ zone: String, locale: String = "tr_TR") -> Calendar {
        var calendar = Calendar(identifier: identifier)
        calendar.timeZone = TimeZone(identifier: zone) ?? .gmt
        calendar.locale = Locale(identifier: locale)
        return calendar
    }

    /// What `DateFormatter` writes in Turkish, which is what stood here before.
    private static func turkish(_ pattern: String, _ dates: [Date], in calendar: Calendar) -> [String] {
        let formatter = DateFormatter()
        formatter.calendar = calendar
        formatter.timeZone = calendar.timeZone
        formatter.locale = Locale(identifier: "tr_TR")
        formatter.dateFormat = pattern
        return dates.map(formatter.string)
    }

    private static func times(_ dates: [Date], in calendar: Calendar, _ language: Language) -> [String] {
        Language.$rehearsed.withValue(language) { dates.map { PastState.time(of: $0, in: calendar) } }
    }

    @Test("the clock runs from 00.00 to 23.59 and follows the change of the clocks", arguments: [
        ("GMT", ["00.00", "12.00", "06.59", "07.00", "05.59", "06.00", "23.59", "21.05"], ["12:00 AM", "12:00 PM", "6:59 AM", "7:00 AM", "5:59 AM", "6:00 AM", "11:59 PM", "9:05 PM"]),
        ("Europe/Istanbul", ["03.00", "15.00", "09.59", "10.00", "08.59", "09.00", "02.59", "00.05"], ["3:00 AM", "3:00 PM", "9:59 AM", "10:00 AM", "8:59 AM", "9:00 AM", "2:59 AM", "12:05 AM"]),
        ("America/New_York", ["19.00", "07.00", "01.59", "03.00", "01.59", "01.00", "18.59", "17.05"], ["7:00 PM", "7:00 AM", "1:59 AM", "3:00 AM", "1:59 AM", "1:00 AM", "6:59 PM", "5:05 PM"]),
    ])
    func clocks(zone: String, turkish: [String], english: [String]) {
        let calendar = Self.calendar(.gregorian, zone)
        #expect(Self.times(Self.moments, in: calendar, .turkish) == turkish)
        #expect(Self.times(Self.moments, in: calendar, .english).map { $0.replacing("\u{202F}", with: " ") } == english)
    }

    @Test("Turkish is written as before, after any change of calendar, zone, locale or language", arguments: [
        Calendar.Identifier.gregorian, .iso8601, .buddhist, .japanese, .republicOfChina, .persian, .islamicUmmAlQura, .hebrew, .chinese,
    ])
    func asBefore(identifier: Calendar.Identifier) {
        let now = Self.moments[6]
        // there and back again, so that nothing of the one before is left over
        for zone in Self.zones + Self.zones.reversed() {
            for locale in ["tr_TR", "en_US"] {
                let calendar = Self.calendar(identifier, zone, locale: locale)
                #expect(Self.times(Self.moments, in: calendar, .turkish) == Self.turkish("HH.mm", Self.moments, in: calendar), "\(zone) \(locale)")
                _ = Self.times(Self.moments, in: calendar, .english)
                // the first of them are days or months before `now`, the last one is a year before
                for (day, pattern) in [(Self.moments[0], "d MMMM EEEE"), (Self.moments[2], "d MMMM EEEE"), (Self.moments[7], "d MMMM yyyy")] {
                    let isThisYear = calendar.isDate(day, equalTo: now, toGranularity: .year)
                    let written = Self.turkish(isThisYear ? "d MMMM EEEE" : "d MMMM yyyy", [day], in: calendar)
                    #expect(Language.$rehearsed.withValue(.turkish) { [PastState.name(of: day, now: now, in: calendar)] } == written, "\(zone) \(locale) \(pattern)")
                }
            }
        }
    }

    @Test("lists that are written at the same time keep their own zone and language", arguments: [50, 500])
    func together(rows: Int) async {
        let start = Self.moments[4]
        let dates = (0..<rows).map { start.addingTimeInterval(Double($0) * 3_671) }
        let lists = Self.zones.flatMap { zone in [Language.turkish, .english].map { (zone, $0) } }
        let alone = lists.map { Self.times(dates, in: Self.calendar(.gregorian, $0.0), $0.1) }
        await withTaskGroup(of: (Int, [String]).self) { group in
            for turn in 0..<lists.count * 4 {
                group.addTask {
                    let (zone, language) = lists[turn % lists.count]
                    return (turn % lists.count, Self.times(dates, in: Self.calendar(.gregorian, zone), language))
                }
            }
            for await (list, written) in group { #expect(written == alone[list], "\(lists[list])") }
        }
    }
}
