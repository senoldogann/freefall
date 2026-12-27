import AlarmKit
import Foundation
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
