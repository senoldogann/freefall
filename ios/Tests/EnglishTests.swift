import Foundation
import Looks
import Reflex
import Testing

@testable import Freefall

/// The app on a phone whose language is English. The others all run in Turkish.
@MainActor
@Suite("In English")
struct EnglishTests {
    private func inEnglish<Result>(_ work: () throws -> Result) rethrows -> Result { try Language.$rehearsed.withValue(.english, operation: work) }

    /// iOS writes a narrow space before AM.
    private func plain(_ text: String) -> String { text.replacing("\u{202F}", with: " ") }

    private var calendar: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .gmt
        return calendar
    }

    @Test("both languages are in the app, and nothing changes in Turkish")
    func texts() throws {
        #expect(Set(Bundle.main.localizations).isSuperset(of: ["en", "tr"]))
        #expect(Language.now == .turkish)
        #expect(localized("Vazgeç") == "Vazgeç" && inEnglish { localized("Vazgeç") } == "Cancel")
        for permission in Permission.allCases { #expect(permission.title != inEnglish { permission.title }) }
        let asks = { (language: String) in Bundle.main.path(forResource: language, ofType: "lproj").flatMap(Bundle.init(path:))?.localizedString(forKey: "NSMicrophoneUsageDescription", value: nil, table: "InfoPlist") }
        #expect(asks("en")?.hasPrefix("To hear") == true)
        #expect(asks("tr") == Bundle.main.infoDictionary?["NSMicrophoneUsageDescription"] as? String)
    }

    @Test("the Mac is told in which language it speaks to him")
    func settings() throws {
        let told = { () throws -> String? in
            let settings = try JSONSerialization.jsonObject(with: JSONEncoder().encode(WireSettings(.usual, worksAlone: false)))
            return (settings as? [String: Any])?["language"] as? String
        }
        #expect(try told() == "tr" && inEnglish(told) == "en")
    }

    @Test("days and times are said as the phone writes them")
    func days() throws {
        let days = Days(calendar: calendar)
        let day = try #require(calendar.date(from: DateComponents(year: 2030, month: 1, day: 8, hour: 7)))
        inEnglish {
            #expect(plain(days.at(day)) == "at 7:00 AM" && days.day(day) == "on Tuesday, January 8" && days.date(day) == "Tuesday, January 8, 2030")
            #expect(days.days([2, 3, 4, 5, 6]) == "on weekdays" && days.days([3, 6]) == "every Tuesday and Friday" && days.days([1, 2]) == "every Monday and Sunday")
            #expect(Days.duration(4800) == "1 hour, 20 minutes" && plain(Days.written("Weekdays 18:30")) == "Weekdays 6:30 PM")
        }
        #expect(days.at(day) == "07.00'de" && days.day(day) == "8 Ocak salı" && Days.duration(4800) == "1 saat 20 dakika" && Days.written("Hafta içi 18:30") == "Hafta içi 18.30")
    }

    @Test("dates use Gregorian words even when the phone uses another calendar")
    func gregorianDates() throws {
        var calendar = Calendar(identifier: .coptic)
        calendar.timeZone = try #require(TimeZone(secondsFromGMT: 9 * 3600))
        let date = try #require(ISO8601DateFormatter().date(from: "2026-09-05T15:30:00Z"))
        try #require(calendar.component(.month, from: date) == 13)
        let days = Days(calendar: calendar)
        inEnglish { #expect(days.date(date) == "Sunday, September 6, 2026") }
        #expect(days.date(date) == "6 Eylül 2026, pazar")
    }

    @Test("the phone understands an order by itself with the parser of the language")
    func orders() {
        let assistant = Assistant.shared
        #expect(assistant.order(for: "saat kaç") == .fact(.time) && assistant.order(for: "what time is it") == nil)
        inEnglish {
            #expect(assistant.order(for: "what time is it") == .fact(.time) && assistant.order(for: "saat kaç") == nil)
            #expect(assistant.order(for: "set a timer for ten minutes") == .timer(seconds: 600))
        }
    }

    @Test("in English only what hardly goes on ends a sentence early")
    func endsEarly() {
        let alarm = Order.alarm(.init(at: .now, days: [], label: ""))
        #expect(Assistant.endsEarly(alarm) && Assistant.endsEarly(.fact(.time)))
        inEnglish { #expect(!Assistant.endsEarly(alarm) && !Assistant.endsEarly(.timer(seconds: 3600)) && Assistant.endsEarly(.fact(.time))) }
    }

    @Test("stopping, going on and thanks are understood without anybody who thinks, and nothing else is", arguments: [
        ("Never mind.", LeftBehind.drop), ("stop", .drop), ("Don't", .drop), ("No, thanks", .drop), ("continue", .goOn), ("OK, go on please", .goOn), ("continue where you left off", .goOn),
        ("stop the music", .other), ("don't continue", .other), ("cancel my appointment", .other), ("yeah no", .other), ("continue the song", .other), ("go on Instagram", .other),
    ])
    func words(said: String, meaning: LeftBehind) { #expect(EnglishWords.meaning(of: said) == meaning) }

    @Test func thanks() {
        #expect(EnglishWords.isFarewell("Thank you very much") && EnglishWords.isFarewell("OK, that's all") && !EnglishWords.isFarewell("is that all my mail") && !EnglishWords.isFarewell(""))
    }

    @Test("only the voice of the iPhone speaks English")
    func voice() {
        inEnglish { #expect(Voice.all == [.yelda] && Voice.chosen == .yelda) }
        #expect(Voice.yelda.name == "Yelda")
    }
}
