import Foundation
@testable import Looks
import LooksStudio
import SwiftUI
import Testing

@Suite("Turkish and English")
struct LanguageTests {
    private struct Catalog: Decodable {
        struct Entry: Decodable { let localizations: [String: Text] }
        struct Text: Decodable {
            let stringUnit: Unit?
            let variations: [String: [String: Text]]?

            var texts: [String] { stringUnit.map { [$0.value] } ?? (variations ?? [:]).values.flatMap(\.values).flatMap(\.texts) }
        }
        struct Unit: Decodable { let value: String }

        let strings: [String: Entry]
    }

    private static let folder = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../../Sources/Looks").standardized
    private static let ios = folder.appending(path: "../../..").standardized

    private static func catalog(_ url: URL) throws -> Catalog { try JSONDecoder().decode(Catalog.self, from: Data(contentsOf: url)) }

    /// What stands between the values of a text, whatever they are.
    private static func pieces(_ text: String) -> [String] {
        text.split(separator: /%(?:\d+\$)?(?:@|lld|lf)/, omittingEmptySubsequences: false).map { String($0).replacing("%%", with: "%") }
    }

    private static func files(in folder: URL) -> [URL] {
        FileManager.default.enumerator(at: folder, includingPropertiesForKeys: nil)?.compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" } ?? []
    }

    /// The texts in `localized("…")`, and the names of the looks, with nothing in the places where a value goes.
    private static func written(in folder: URL) throws -> [[String]] {
        try files(in: folder).flatMap { file in
            let source = try String(contentsOf: file, encoding: .utf8)
            let beginnings = ["localized(\""] + (file.path().contains("/Designs/") ? ["        name: \"", "motto: \""] : [])
            return beginnings.flatMap(source.ranges(of:)).map { found in
                var (pieces, piece, rest) = ([String](), "", source[found.upperBound...])
                while let letter = rest.popFirst(), letter != "\"" {
                    guard letter == "\\" else { piece.append(letter); continue }
                    guard let next = rest.popFirst() else { break }
                    guard next == "(" else { piece.append(next == "n" ? "\n" : next); continue }
                    var depth = 1
                    while depth > 0, let letter = rest.popFirst() { depth += letter == "(" ? 1 : letter == ")" ? -1 : 0 }
                    pieces.append(piece)
                    piece = ""
                }
                return pieces + [piece]
            }
        }
    }

    /// Whoever writes a text or changes one hears here that it has no English. The catalogs are `Looks/Sources/Looks/Localizable.xcstrings` and `Shared/Localizable.xcstrings`.
    @Test("every text that is written in Turkish has its English", arguments: [(["Looks/Sources/Looks"], "Looks/Sources/Looks"), (["App", "Camera", "Shared", "Widgets"], "Shared")])
    func isThere(sources: [String], place: String) throws {
        let catalog = try Self.catalog(Self.ios.appending(path: "\(place)/Localizable.xcstrings"))
        let known = Set(catalog.strings.filter { $1.localizations["en"]?.texts.isEmpty == false }.keys.map(Self.pieces))
        let written = try sources.flatMap { try Self.written(in: Self.ios.appending(path: $0)) }
        #expect(!written.isEmpty)
        for text in Set(written).subtracting(known) { Issue.record("no English in \(place)/Localizable.xcstrings: \(text.joined(separator: "…"))") }
        // what iOS looks up itself, such as the name of a shortcut, stands there without `localized`
        let source = try sources.flatMap { Self.files(in: Self.ios.appending(path: $0)) }.map { try String(contentsOf: $0, encoding: .utf8) }.joined()
        for text in Set(known).subtracting(written) where !source.contains("\"\(text.joined())\"") { Issue.record("nobody says this any more: \(text.joined(separator: "…"))") }
    }

    /// The Turkish of the catalog is what is written in the code, so that nothing changes for him.
    @Test(arguments: ["Looks/Sources/Looks", "Shared"])
    func turkishStaysAsItIsWritten(place: String) throws {
        for (key, entry) in try Self.catalog(Self.ios.appending(path: "\(place)/Localizable.xcstrings")).strings {
            #expect(entry.localizations["tr"]?.texts == [key])
            let english = try #require(entry.localizations["en"]?.texts)
            #expect(!english.contains { $0.contains(/[çğıöşüÇĞİÖŞÜ]/) || $0.contains("!") }, "\(english)")
            #expect(english.allSatisfy { Self.pieces($0).count == Self.pieces(key).count }, "\(english) says something else than \(key)")
        }
    }

    @Test("a text is there in both languages, and one is not many")
    func both() {
        Language.$rehearsed.withValue(.turkish) { #expect(localized("Geçmiş") == "Geçmiş" && localized("\(3) satır daha") == "3 satır daha") }
        Language.$rehearsed.withValue(.english) {
            #expect(localized("Geçmiş") == "History")
            #expect([1, 3].map { localized("\($0) satır daha") } == ["1 more line", "3 more lines"])
            #expect(OwnKeyState.money(250) == "$2.50" && Look.ink.name == "Ink" && LookFilter.light.name == "Light")
        }
        #expect(OwnKeyState.money(250) == "2,50 $" && Look.ink.name == "Mürekkep")
    }

    @Test("days and times are written as in his language")
    func days() throws {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .gmt
        let day = try #require(calendar.date(from: DateComponents(year: 2026, month: 12, day: 24, hour: 9, minute: 38)))
        let later = try #require(calendar.date(byAdding: .day, value: 4, to: day))
        let said = { [PastState.name(of: day, now: later, in: calendar), PastState.name(of: day, now: day, in: calendar), PastState.time(of: day, in: calendar)] }
        #expect(said() == ["24 Aralık Perşembe", "Bugün", "09.38"])
        #expect(Language.$rehearsed.withValue(.english, operation: said).map { $0.replacing("\u{202F}", with: " ") } == ["Thursday, December 24", "Today", "9:38 AM"])
    }

    @Test("a long answer in English is laid out in rows, and no word of it is lost")
    func answers() throws {
        try Language.$rehearsed.withValue(.english) {
            for (name, state) in Samples.answers {
                let answer = Answer(state.flight.status, to: state.flight.heard)
                // that keeps the order it was written in (`MarkdownTests`)
                if answer.isWritten { continue }
                let under = try #require(answer.unfolded)
                #expect(Answer.words(of: under) == Answer.words(of: state.flight.status), "\(name)")
            }
            let rows = { (name: String) -> [Answer.Row] in
                let state = Samples.answers.first { $0.name == name }?.state
                return (state.flatMap { Answer($0.flight.status, to: $0.flight.heard).unfolded }?.blocks ?? []).flatMap { block -> [Answer.Row] in if case let .rows(rows) = block { rows } else { [] } }
            }
            #expect(rows("day").prefix(3).compactMap(\.lead?.text) == ["9:30 AM", "1 PM", "5:45 PM"])
            #expect(rows("list").compactMap(\.trail?.text).contains("600 m"), "\(rows("list"))")
            #expect(rows("recipe").contains { $0.lead?.text == "1.5 cups" })
        }
    }
}
