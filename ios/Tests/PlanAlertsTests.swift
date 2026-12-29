import Foundation
import Testing

@testable import Freefall

@Suite("What iOS announces of the plans")
struct PlanAlertsTests {
    private func plan(_ id: Int, _ slots: String) throws -> KeptPlans.Row {
        try JSONDecoder().decode(KeptPlans.Row.self, from: Data(#"{"id":\#(id),"task":"Deneme","when":"Her gün 08:00","slots":[\#(slots)]}"#.utf8))
    }

    private func next(_ alert: PlanAlert, after now: String) throws -> String {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = try #require(TimeZone(identifier: "UTC"))
        let now = try Date(now, strategy: .iso8601)
        return try #require(calendar.nextDate(after: now, matching: alert.time, matchingPolicy: .nextTime)).formatted(.iso8601)
    }

    @Test("each kind comes at its time, and only one for a single time comes once")
    func times() throws {
        let one = { (slot: String) in try #require(PlanAlert.all(for: [plan(1, slot)]).alerts.first) }
        // a Tuesday
        let now = "2026-12-29T09:00:00Z"
        let daily = try one(#"{"kind":"daily","hour":8,"minute":5}"#)
        #expect(try next(daily, after: now) == "2026-12-30T08:05:00Z" && daily.repeats)
        for (day, date) in [(1, "2027-01-04"), (2, "2027-01-05"), (3, "2026-12-30"), (6, "2027-01-02"), (7, "2027-01-03")] {
            let weekly = try one(#"{"kind":"weekly","day":\#(day),"hour":8,"minute":0}"#)
            #expect(try next(weekly, after: now) == "\(date)T08:00:00Z" && weekly.repeats, "day \(day)")
        }
        let once = try one(#"{"kind":"once","date":"2027-02-03","hour":18,"minute":30}"#)
        #expect(try next(once, after: now) == "2027-02-03T18:30:00Z" && !once.repeats)
    }

    @Test("a plan is announced for all its days or not at all, and whoever is left out is named")
    func room() throws {
        let day = { (day: Int) in #"{"kind":"weekly","day":\#(day),"hour":8,"minute":0}"# }
        let workdays = (1...5).map(day).joined(separator: ",")
        let plans = try (1...13).map { try plan($0, workdays) } + [plan(14, day(1))]
        let (alerts, left) = PlanAlert.all(for: plans)
        // twelve times five, and one more has room where five have not
        #expect(alerts.count == 61 && left == [13])
        #expect(Set(alerts.map(\.id)).count == alerts.count)
    }

    @Test("one that was moved to another time is another one for iOS, which would keep the old time otherwise")
    func moved() throws {
        let ids = try ["8", "9"].map { hour in try PlanAlert.all(for: [plan(1, #"{"kind":"daily","hour":\#(hour),"minute":0}"#)]).alerts.map(\.id) }
        #expect(ids[0] != ids[1])
    }
}
