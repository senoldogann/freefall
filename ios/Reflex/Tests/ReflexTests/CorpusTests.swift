import Foundation
import Testing

@testable import Reflex

/// The corpus of everyday Turkish orders, kept as data beside the tests.
@Suite("The corpus of plain orders")
struct CorpusTests {
    private static let intents: Set<String> = [
        "alarm", "timer", "reminder", "event", "agenda", "weather", "near", "fact", "answer", "exchange", "chance", "loudness",
        "alarms", "silence", "visit", "copy", "person", "undo", "mixed", "none",
    ]

    private func rows(_ name: String) throws -> [[String]] {
        let url = try #require(Bundle.module.url(forResource: name, withExtension: "tsv"), "\(name).tsv is missing")
        let text = try String(contentsOf: url, encoding: .utf8)
        let lines = text.split(whereSeparator: \.isNewline).map { $0.split(separator: "\t", omittingEmptySubsequences: false).map(String.init) }
        try #require(lines.first == ["id", "intent", "sentence", "expected"], "\(name).tsv has a wrong header")
        return Array(lines.dropFirst())
    }

    @Test(arguments: [("dev", 557), ("held", 278)])
    func everyRowIsComplete(name: String, count: Int) throws {
        let rows = try rows(name)
        #expect(rows.count == count)
        #expect(rows.allSatisfy { $0.count == 4 })
        let ids = rows.map { $0[0] }
        #expect(Set(ids).count == ids.count)
        #expect(rows.allSatisfy { !$0[2].isEmpty && !$0[3].isEmpty })
        #expect(rows.allSatisfy { Self.intents.contains($0[1]) })
        let sentences = rows.map { $0[2] }
        #expect(Set(sentences).count == sentences.count)
    }

    @Test func theKnownMistakesAreInTheDevelopmentSet() throws {
        let rows = try rows("dev")
        let byID = Dictionary(uniqueKeysWithValues: rows.map { ($0[0], $0) })
        #expect(byID["D0127"]?.last == "event Öğle randevusu 2026-12-25 13:00")
        #expect(byID["D0140"]?.last == "-")
    }
}
