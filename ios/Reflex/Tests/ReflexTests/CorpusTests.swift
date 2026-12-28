import Foundation
import Testing

@testable import Reflex

/// The corpus of everyday Turkish orders, kept as data beside the tests.
@Suite("The corpus of plain orders")
struct CorpusTests {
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

    /// Run a corpus file through the parser, one outcome per row, in file order.
    private func outcomes(_ name: String) throws -> [Outcome] {
        let reflex = Reflex(calendar: calendar)
        return try rows(name).filter { $0.count == 4 }.map { columns in
            Outcome(
                id: columns[0], intent: columns[1], sentence: columns[2], expected: columns[3],
                actual: short(reflex.order(for: columns[2], now: noon))
            )
        }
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
        let rows = try rows("held.golden").filter { $0.count == 5 }
        #expect(rows.count == 278, "held.golden.tsv has \(rows.count) rows, expected 278")
        let reflex = Reflex(calendar: calendar)
        let differing = rows.compactMap { columns -> String? in
            let actual = short(reflex.order(for: columns[2], now: noon))
            return actual == columns[4] ? nil : "\(columns[0]): \(columns[2]): expected \(columns[3]), golden \(columns[4]), got \(actual)"
        }
        #expect(differing.isEmpty, "held.golden.tsv differs (\(differing.count) row(s)); first: \(differing.first ?? "")")
    }
}
