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

    /// One corpus row and what the parser gave for it.
    private struct Outcome {
        let id: String
        let intent: String
        let sentence: String
        let expected: String
        let actual: String

        var isCorrect: Bool { actual == expected }
        var isWrong: Bool { actual != expected && actual != "-" }
    }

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

    /// Run a corpus file through the parser, one outcome per row, in file order.
    private func outcomes(_ name: String) throws -> [Outcome] {
        let reflex = Reflex(calendar: Self.calendar)
        return try rows(name).filter { $0.count == 4 }.map { columns in
            Outcome(
                id: columns[0], intent: columns[1], sentence: columns[2], expected: columns[3],
                actual: short(reflex.order(for: columns[2], now: Self.noon))
            )
        }
    }

    private static let goldenHeader = "id\tintent\tsentence\texpected\tactual"

    /// One line per sentence: the sentence, what was expected and what the parser gave.
    private static func goldenLine(_ outcome: Outcome) -> String {
        [outcome.id, outcome.intent, outcome.sentence, outcome.expected, outcome.actual].joined(separator: "\t")
    }

    /// The parser runs on the development set, misunderstands nothing, and stays at least as good as today.
    @Test func theParserUnderstandsTheDevelopmentSetAndMisunderstandsNothing() throws {
        let outcomes = try outcomes("dev")
        let wrong = outcomes.filter(\.isWrong).map { "\($0.id): \($0.sentence): expected \($0.expected), got \($0.actual)" }
        let correct = outcomes.filter(\.isCorrect).count
        #expect(wrong.isEmpty, "misunderstood: \(wrong.joined(separator: " | "))")
        #expect(correct >= 690, "correct \(correct), expected at least 690")
    }

    /// The held set is pinned in `held.golden.tsv`: the parser must give the same answer for every row.
    /// If a row differs, the failure names the first one with its sentence, expected answer and what came out.
    @Test func theHeldSetMatchesItsGoldenFile() throws {
        let url = try #require(Bundle.module.url(forResource: "held.golden", withExtension: "tsv"), "held.golden.tsv is missing")
        let golden = try String(contentsOf: url, encoding: .utf8)
        let goldenLines = golden.split(whereSeparator: \.isNewline).map(String.init)
        let outcomes = try outcomes("held")
        let expectedLines = [Self.goldenHeader] + outcomes.map(Self.goldenLine)
        let differing = (0..<max(goldenLines.count, expectedLines.count)).filter { index in
            let actual = index < expectedLines.count ? expectedLines[index] : nil
            let stored = index < goldenLines.count ? goldenLines[index] : nil
            return actual != stored
        }
        guard let first = differing.first else { return }
        let message: String
        if first == 0 {
            message = "header: expected \"\(expectedLines[0])\", got \"\(goldenLines.first ?? "no line")\""
        } else if first - 1 < outcomes.count {
            let row = outcomes[first - 1]
            let stored = first < goldenLines.count ? goldenLines[first] : "no line"
            message = "row \(first) of \(outcomes.count): \(row.id) \"\(row.sentence)\": expected \(row.expected), got \(row.actual) (golden has \"\(stored)\")"
        } else {
            message = "golden has an extra line at \(first): \"\(goldenLines[first])\""
        }
        #expect(differing.isEmpty, "held.golden.tsv differs (\(differing.count) line(s)); first: \(message)")
    }

    @Test func theKnownMistakesAreInTheDevelopmentSet() throws {
        let rows = try rows("dev")
        let byID = Dictionary(uniqueKeysWithValues: rows.filter { $0.count == 4 }.map { ($0[0], $0) })
        #expect(byID["D0127"]?.last == "event Öğle randevusu 2026-12-25 13:00")
        #expect(byID["D0140"]?.last == "-")
    }
}
