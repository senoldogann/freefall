import Foundation
import Testing

@testable import Reflex

/// The corpus of everyday English orders, kept as data beside the tests.
@Suite("The corpus of plain English orders")
struct EnglishCorpusTests {
    /// The parser runs on the English sentences, misunderstands nothing, and stays at least as good as today.
    @Test func theParserUnderstandsTheEnglishSetAndMisunderstandsNothing() throws {
        let url = try #require(Bundle.module.url(forResource: "dev.en", withExtension: "tsv"), "dev.en.tsv is missing")
        let rows = try String(contentsOf: url, encoding: .utf8).split(whereSeparator: \.isNewline).dropFirst()
            .map { $0.split(separator: "\t", omittingEmptySubsequences: false).map(String.init) }
        #expect(rows.allSatisfy { $0.count == 4 })
        let reflex = EnglishReflex(calendar: calendar)
        var wrong: [String] = [], left: [String] = [], understood = 0
        for row in rows where row.count == 4 {
            let actual = short(reflex.order(for: row[2], now: noon))
            if actual == row[3] {
                understood += row[3] == "-" ? 0 : 1
            } else if actual == "-" {
                left.append("\(row[0]): \(row[2]): expected \(row[3])")
            } else {
                wrong.append("\(row[0]): \(row[2]): expected \(row[3]), got \(actual)")
            }
        }
        #expect(wrong.isEmpty, "misunderstood (\(wrong.count)):\n\(wrong.joined(separator: "\n"))")
        #expect(understood >= 381, "understood \(understood); left to the model (\(left.count)):\n\(left.joined(separator: "\n"))")
    }
}
