import Foundation
import Testing

@testable import Reflex

/// `spoken.golden.json` holds what was said before the patterns were built only once, for short answers, numbers, times,
/// dates, addresses, money, every foreign name in several ways of writing it, and answers of over a thousand letters. A row
/// is a text, then `spoken` of it, `sounded` of that, `sounded`, `readable` and `dotted` of the text; null where nothing
/// changes. After a change of what is said on purpose, `REWRITE_GOLDEN=1 swift test --filter SpokenGolden` writes it anew.
@Suite("What is said stays the same to the letter")
struct SpokenGoldenTests {
    private static func row(_ text: String) -> [String?] {
        let spoken = Turkish.spoken(text)
        func other(_ value: String, than base: String) -> String? { value.utf8.elementsEqual(base.utf8) ? nil : value }
        return [text, other(spoken, than: text), other(Turkish.sounded(spoken), than: spoken), other(Turkish.sounded(text), than: text), other(Turkish.readable(text), than: text), other(Turkish.dotted(text), than: text)]
    }

    /// Strings are equal to Swift when they only look alike, so the bytes are held against each other.
    private static func isSame(_ one: [String?], _ other: [String?]) -> Bool { one.map { $0.map { Array($0.utf8) } } == other.map { $0.map { Array($0.utf8) } } }

    private static func golden() throws -> [[String?]] {
        let url = try #require(Bundle.module.url(forResource: "spoken.golden", withExtension: "json"))
        return try JSONDecoder().decode([[String?]].self, from: Data(contentsOf: url))
    }

    @Test func everyText() throws {
        let golden = try Self.golden()
        #expect(golden.count >= 1500)
        let now = golden.map { Self.row($0[0] ?? "") }
        if ProcessInfo.processInfo.environment["REWRITE_GOLDEN"] != nil {
            let encoder = JSONEncoder()
            encoder.outputFormatting = .withoutEscapingSlashes
            let lines = try now.map { String(decoding: try encoder.encode($0), as: UTF8.self) }
            let file = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "Resources/spoken.golden.json")
            try ("[\n" + lines.joined(separator: ",\n") + "\n]\n").write(to: file, atomically: true, encoding: .utf8)
            return
        }
        let differing = zip(golden, now).filter { !Self.isSame($0, $1) }
        #expect(differing.isEmpty, "\(differing.count) differ; first: \(String(describing: differing.first))")
    }

    @Test func manyAtOnce() async throws {
        // every fifth row is enough to meet each other at the lock
        let golden = try Self.golden().enumerated().filter { $0.offset % 5 == 0 }.map(\.element)
        let differing = await withTaskGroup(of: Int.self) { group in
            for first in 0..<8 {
                group.addTask { stride(from: first, to: golden.count, by: 8).filter { !Self.isSame(golden[$0], Self.row(golden[$0][0] ?? "")) }.count }
            }
            return await group.reduce(0, +)
        }
        #expect(differing == 0)
    }

    /// `sounded` searches for a name only where its letters are found in the lowercased text. That is right as long as
    /// nothing that the pattern, ignoring case, takes for a letter or a space of a name lowers to anything else.
    @Test func noNameCanBeMissed() throws {
        let letters = "abcdefghijklmnopqrstuvwxyz "
        let any = try Regex("(?:\(letters.map(String.init).joined(separator: "|")))").ignoresCase()
        let each = try letters.map { ($0, try Regex(String($0)).ignoresCase()) }
        var taken = 0, missed: [String] = []
        for value in 0...0x10FFFF {
            guard let scalar = Unicode.Scalar(value), scalar.properties.generalCategory != .unassigned, scalar.properties.generalCategory != .privateUse else { continue }
            let text = String(scalar)
            guard text.wholeMatch(of: any) != nil else { continue }
            for (letter, pattern) in each where text.wholeMatch(of: pattern) != nil {
                taken += 1
                if !text.lowercased().utf8.elementsEqual(String(letter).utf8) { missed.append("U+\(String(value, radix: 16)) for \(letter)") }
            }
        }
        // each letter in both cases and the space, at the least
        #expect(taken >= 53 && missed.isEmpty, "\(taken) taken, missed: \(missed)")
    }
}
