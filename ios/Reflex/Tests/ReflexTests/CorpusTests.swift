import Foundation
import Testing

@testable import Reflex

/// The corpus of everyday Turkish orders, kept as data beside the tests.
@Suite("The corpus of plain orders")
struct CorpusTests {
    private static let calendar = {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "Europe/Istanbul")!
        calendar.locale = Locale(identifier: "tr_TR")
        calendar.firstWeekday = 2
        return calendar
    }()

    private static let format = {
        let format = DateFormatter()
        format.calendar = calendar
        format.timeZone = calendar.timeZone
        format.locale = Locale(identifier: "en_US_POSIX")
        format.dateFormat = "yyyy-MM-dd HH:mm"
        return format
    }()

    private static let noon = format.date(from: "2026-12-24 13:10")!

    private func rows(_ name: String) throws -> [[String]] {
        let url = try #require(Bundle.module.url(forResource: name, withExtension: "tsv"), "\(name).tsv is missing")
        let text = try String(contentsOf: url, encoding: .utf8)
        let lines = text.split(whereSeparator: \.isNewline).map { $0.split(separator: "\t", omittingEmptySubsequences: false).map(String.init) }
        return Array(lines.dropFirst())
    }

    /// The same short form as in `ReflexTests.swift`.
    private func short(_ order: Order?) -> String {
        switch order {
        case nil: "-"
        case let .alarm(alarm): "alarm \(Self.format.string(from: alarm.at))\(alarm.days.isEmpty ? "" : " days \(alarm.days.sorted())")\(alarm.label.isEmpty ? "" : " \(alarm.label)")"
        case let .timer(seconds): "timer \(seconds)"
        case let .reminder(title, at, _): "remind \(title)\(at.map { " \(Self.format.string(from: $0))" } ?? "")"
        case let .event(title, start, _, _): "event \(title) \(Self.format.string(from: start))"
        case let .agenda(day): "agenda \(Self.format.string(from: day).prefix(10))"
        case let .weather(day, place): "weather \(Self.format.string(from: day).prefix(10))\(place.map { " \($0)" } ?? "")"
        case let .near(word): "near \(word)"
        case let .fact(fact): "fact \(fact.rawValue)"
        case let .answer(answer): answer
        case let .exchange(exchange): "\(exchange.amount) \(exchange.from.rawValue) \(exchange.into.rawValue)"
        case .chance(.coin): "coin"
        case .chance(.dice): "dice"
        case let .chance(.number(range)): "any of \(range)"
        case .loudness(.up): "louder"
        case .loudness(.down): "less loud"
        case let .loudness(.percent(percent)): "loud \(percent)"
        case let .visit(links, app): "visit \(app) \(links.joined(separator: " "))"
        case let .copy(text): "copy \(text)"
        case let .person(name): "person \(name)"
        case .undo: "undo"
        case .alarms: "alarms"
        case .silence(.everyAlarm): "silence all"
        case .silence(.timers): "silence timers"
        case .silence(.alarm(nil)): "silence the only one"
        case let .silence(.named(name)): "silence \(name)"
        case let .silence(.alarm(time?)):
            String(format: "silence %02d:%02d", time.hour, time.minute) + (time.isOpen ? "?" : "") + (time.day.map { " \(Self.format.string(from: $0).prefix(10))" } ?? "")
        }
    }

    /// The parser runs on the development set, misunderstands nothing, and stays at least as good as today.
    @Test func theParserUnderstandsTheDevelopmentSetAndMisunderstandsNothing() throws {
        let reflex = Reflex(calendar: Self.calendar)
        var correct = 0
        var wrong: [String] = []
        for columns in try rows("dev") where columns.count == 4 {
            let sentence = columns[2]
            let expected = columns[3]
            let actual = short(reflex.order(for: sentence, now: Self.noon))
            if actual == expected { correct += 1 }
            else if actual != "-" { wrong.append("\(columns[0]): \(sentence): expected \(expected), got \(actual)") }
        }
        #expect(wrong.isEmpty, "misunderstood: \(wrong.joined(separator: " | "))")
        #expect(correct >= 484, "correct \(correct), expected at least 484")
    }

    @Test func theKnownMistakesAreInTheDevelopmentSet() throws {
        let rows = try rows("dev")
        let byID = Dictionary(uniqueKeysWithValues: rows.filter { $0.count == 4 }.map { ($0[0], $0) })
        #expect(byID["D0127"]?.last == "event Öğle randevusu 2026-12-25 13:00")
        #expect(byID["D0140"]?.last == "-")
    }
}
