import AlarmKit
import Foundation
import Reflex
import Testing

@testable import Freefall

@Suite("Which alarms ring again after they were stopped")
struct AlarmScheduleTests {
    @Test("only one with days of the week")
    func comesAgain() {
        let morning = AlarmKit.Alarm.Schedule.Relative.Time(hour: 7, minute: 0)
        #expect(AlarmKit.Alarm.Schedule.relative(.init(time: morning, repeats: .weekly([.monday, .friday]))).comesAgain)
        #expect(!AlarmKit.Alarm.Schedule.relative(.init(time: morning, repeats: .never)).comesAgain)
        #expect(!AlarmKit.Alarm.Schedule.fixed(.now).comesAgain)
    }
}

@MainActor
struct WhereHeIsTests {
    /// The app is kept for days, and he flies meanwhile.
    @Test("an alarm is for the clock of the place where he is now")
    func followsTheTimeZone() throws {
        let real = NSTimeZone.default
        defer { NSTimeZone.default = real }
        NSTimeZone.default = try #require(TimeZone(secondsFromGMT: 0))
        let reflex = Reflex(calendar: .autoupdatingCurrent)
        let now = try #require(ISO8601DateFormatter().date(from: "2026-01-15T12:00:00Z"))
        func alarm() -> Date? { if case let .alarm(alarm) = reflex.order(for: "Yarın sabah yediye alarm kur", now: now) { alarm.at } else { nil } }
        #expect(alarm() == ISO8601DateFormatter().date(from: "2026-01-16T07:00:00Z"))
        NSTimeZone.default = try #require(TimeZone(secondsFromGMT: 7200))
        #expect(alarm() == ISO8601DateFormatter().date(from: "2026-01-16T05:00:00Z"))
    }

    @Test("a voice that is not on this phone any more leaves no silence")
    func missingVoice() {
        #expect(Voice.best(of: [.ela, .mert, .yelda], wanted: .mert) == .mert)
        #expect(Voice.best(of: [.yelda], wanted: .mert) == .yelda)
        #expect(Voice.best(of: [.ela, .yelda], wanted: nil) == .ela)
    }
}
