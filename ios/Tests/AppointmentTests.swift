import Foundation
import Looks
import Testing

@testable import Freefall

/// A day of the calendar, told to him and to whoever plans around it.
@Suite("The day in the calendar")
struct AppointmentTests {
    private let days: Days
    private let day: Range<Date>

    init() throws {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .gmt
        let start = try #require(calendar.date(from: DateComponents(year: 2030, month: 1, day: 8)))
        (days, day) = (Days(calendar: calendar), start..<start.addingTimeInterval(24 * 3600))
    }

    private func appointment(_ title: String, _ from: Double, _ to: Double) -> Appointment {
        Appointment(title: title, span: day.lowerBound.addingTimeInterval(from * 3600)..<day.lowerBound.addingTimeInterval(to * 3600))
    }

    @Test("whoever plans around it hears when each ends, and he only when it begins")
    func ends() {
        let two = [appointment("deneme bakım", 9.75, 10.25), appointment("deneme toplantı", 14, 15.5), Appointment(title: "deneme izin", span: nil)]
        #expect(days.spans(of: two, on: day) == "09.45–10.15 deneme bakım, 14.00–15.30 deneme toplantı, tüm gün deneme izin")
        #expect(days.beginnings(of: two) == "09.45 deneme bakım, 14.00 deneme toplantı, tüm gün deneme izin")
        Language.$rehearsed.withValue(.english) {
            #expect(days.spans(of: two, on: day).replacing("\u{202F}", with: " ") == "9:45 AM–10:15 AM deneme bakım, 2:00 PM–3:30 PM deneme toplantı, all day deneme izin")
        }
    }

    @Test("what goes over the edge of the day fills it to its edge")
    func edges() {
        #expect(days.spans(of: [appointment("deneme nöbet", -3, 6.5), appointment("deneme yol", 22, 26)], on: day) == "00.00–06.30 deneme nöbet, 22.00–24.00 deneme yol")
    }

    @Test("nothing of a full day is kept from whoever plans, and he hears the first six")
    func many() {
        let nine = (8..<17).map { appointment("deneme \($0)", Double($0), Double($0) + 0.5) }
        #expect(days.spans(of: nine, on: day).components(separatedBy: ", ").count == 9)
        #expect(days.beginnings(of: nine).hasSuffix("13.00 deneme 13 ve 3 şey daha"))
    }
}
