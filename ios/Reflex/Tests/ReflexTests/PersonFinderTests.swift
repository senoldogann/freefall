import Foundation
import Testing

@testable import Reflex

@Suite("Whom he means")
struct PersonFinderTests {
    private static func person(_ title: String) -> Person { Person(id: title, title: title, names: title.split(separator: " ").map(String.init)) }

    private func meant(_ name: String, _ readings: [String], among titles: [String]) -> PersonFinder.Meant {
        PersonFinder(people: titles.map(Self.person), known: [:]).find(name, in: readings)
    }

    private func titles(_ meant: PersonFinder.Meant) -> [String] {
        switch meant {
        case let .one(person): ["=" + person.title]
        case let .remembered(person): ["~" + person.title]
        case let .ask(people, areMore): people.map(\.title) + (areMore ? ["…"] : [])
        case .nobody: []
        }
    }

    @Test func onlyWhoIsHeardToTheLetterAndHasNoNeighbourIsTakenWithoutAQuestion() {
        #expect(titles(meant("Mehmet", ["Mehmet'i ara"], among: ["Mehmet Kaya", "Ayşe Yılmaz"])) == ["=Mehmet Kaya"])
        #expect(titles(meant("ayşe'ye", ["ayşe'ye geliyorum yaz"], among: ["Mehmet Kaya", "Ayşe Yılmaz"])) == ["=Ayşe Yılmaz"])
        // two of the same name, a neighbour, and his full name
        #expect(titles(meant("Ali", ["Ali'yi ara"], among: ["Ali", "Ali Kaya", "Zeynep"])) == ["Ali", "Ali Kaya"])
        #expect(titles(meant("Johanna", ["Johanna'yı ara"], among: ["Johanna", "Yohanna"])) == ["Johanna", "Yohanna"])
        #expect(titles(meant("Ali Kaya", ["Ali Kaya'yı ara"], among: ["Ali Demir", "Ali Kaya", "Zeynep"])).first?.hasSuffix("Ali Kaya") == true)
        #expect(titles(meant("Zeynep", ["Zeynep'i ara"], among: ["Ali", "Mehmet"])) == [])
        // two letters of five are another name, not the same one heard badly
        #expect(titles(meant("Deniz", ["Deniz'i ara"], among: ["Yeliz", "Defne"])) == [])
        #expect(titles(meant("", [], among: ["Ali"])) == [])
    }

    /// As the contacts have it: the first name is one field, whatever stands in it.
    @Test func whoeverHasTwoFirstNamesIsCalledByEither() {
        let can = Person(id: "1", title: "Ali Can Veli", names: ["Ali Can", "Veli"]), kaya = Person(id: "2", title: "Ali Kaya", names: ["Ali", "Kaya"])
        let marie = Person(id: "3", title: "Anne-Marie Laine", names: ["Anne-Marie", "Laine"])
        let finder = PersonFinder(people: [can, kaya, marie], known: [:])
        let find = { (name: String) in Set(titles(finder.find(name, in: ["\(name)'i ara"]))) }
        #expect(find("Ali") == ["Ali Can Veli", "Ali Kaya"])
        #expect(find("Can") == ["=Ali Can Veli"] && find("Ali Can") == ["=Ali Can Veli"] && find("Ali Can Veli") == ["=Ali Can Veli"] && find("Can Veli") == ["=Ali Can Veli"])
        #expect(find("Marie") == ["=Anne-Marie Laine"] && find("Anne Marie") == ["=Anne-Marie Laine"])
    }

    /// Nobody goes through a list of all who are called Mehmet, and nobody is told that there is none.
    @Test func ofManyWithOneNameHeHasToSayMore() {
        let all = ["Mehmet Kaya", "Mehmet Demir", "Mehmet Aydın", "Mehmet Yılmaz", "Zeynep"]
        #expect(titles(meant("Mehmet", ["Mehmet'i ara"], among: all)) == ["…"])
        #expect(titles(meant("Mehmet Yılmaz", ["Mehmet Yılmaz'ı ara"], among: all)) == ["=Mehmet Yılmaz"])
        #expect(titles(meant("Mehmet", ["Mehmet'i ara"], among: Array(all.dropFirst()))).count == 3)
        let known = PersonFinder(people: all.map(Self.person), known: ["mehmet": "Mehmet Aydın"])
        #expect(titles(known.find("Mehmet", in: ["Mehmet'i ara"])) == ["Mehmet Aydın", "…"])
    }

    @Test func theOtherReadingsCountOnlyInThePlaceOfTheName() {
        let readings = ["Yana'yı ara", "Jana'yı ara", "Juliana'yı ara"]
        #expect(titles(meant("Yana", readings, among: ["Juliana", "Mehmet"])) == ["Juliana"])
        // "ara" stands in every reading, and nobody is called for it
        #expect(titles(meant("Umut", ["Umut'u ara", "Umud'u ara"], among: ["Ara", "Mehmet"])) == [])
        #expect(titles(meant("Ya neye", ["Ya neye mesaj yaz", "Yanne'ye mesaj yaz"], among: ["Janne", "Mehmet"])) == ["Janne"])
    }

    @Test func whatHeSaidYesToIsNotAskedAgain() {
        let people = ["Julia Virtanen", "Hülya Kaya"].map(Self.person)
        #expect(titles(PersonFinder(people: people, known: [:]).find("Hülya", in: ["Hülya'yı ara"])) == ["=Hülya Kaya"])
        let key = PersonFinder.key("Yana", in: ["Yana'yı ara"])
        #expect(titles(PersonFinder(people: people, known: [key ?? "": "Julia Virtanen"]).find("Yana'yı", in: ["Yana'yı ara"])) == ["~Julia Virtanen"])
        // somebody who is not in the contacts any more is nobody
        #expect(titles(PersonFinder(people: [], known: ["yana": "Julia Virtanen"]).find("Yana", in: ["Yana'yı ara"])) == [])
    }

    /// What was said about one name says nothing about another that begins the same, nor about somebody else of the same name.
    @Test func aYesIsForOneNameOnly() {
        #expect(PersonFinder.key("O'Neil", in: ["O'Neil'i ara"]) == "oneil" && PersonFinder.key("O'Brien", in: ["O'Brien'ı ara"]) == "obrien")
        let two = ["Ali Demir", "Ali Kaya", "Zeynep"].map(Self.person)
        #expect(titles(PersonFinder(people: two, known: ["ali": "Ali Kaya"]).find("Ali", in: ["Ali'yi ara"])) == ["Ali Kaya", "Ali Demir"])
        #expect(titles(PersonFinder(people: two, known: ["aly": "Ali Kaya"]).find("Aly", in: ["Aly'yi ara"])) == ["Ali Kaya", "Ali Demir"])
        #expect(titles(meant("Sean", ["Sean O'Neil'i ara"], among: ["Sean O'Neil", "Zeynep"])) == ["=Sean O'Neil"])
    }

    @Test(arguments: [("Işıl", "isil"), ("Юлия", "ulia"), ("Mäkelä", "makela"), ("İlkka", "ilkka"), ("Ilkka", "ilkka"), ("Anne-Marie", "annemarie"), ("👍 2", "")])
    func lettersAreCompared(name: String, letters: String) { #expect(PersonFinder.letters(name) == letters) }

    // MARK: names nobody of us has chosen

    private struct Clip {
        let voice: String
        let name: String
        let readings: [String]
        /// What stands before the "ara" of the request.
        var said: String { readings.first.map { $0.split(separator: " ").dropLast().joined(separator: " ") } ?? "" }
    }

    /// The most common first names of twelve countries, public (github.com/sigpwned/popular-names-by-country-dataset), said on a Mac and written down by
    /// the recognizer, as `tools/names` says.
    private static let clips: [Clip] = {
        guard let file = Bundle.module.url(forResource: "names", withExtension: "tsv"), let text = try? String(contentsOf: file, encoding: .utf8) else { return [] }
        return text.split(separator: "\n").map { line in
            let fields = line.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
            return Clip(voice: fields[1], name: fields[2], readings: fields[3].split(separator: "|").map(String.init))
        }
    }()

    @Test func nobodyElseIsTakenForHim() {
        #expect(Self.clips.count == 478)
        let everybody = Set(Self.clips.map(\.name)).sorted().map { Person(id: $0, title: $0, names: [$0]) }
        let all = PersonFinder(people: everybody, known: [:])
        var (taken, asked, wrong, absent) = (0, 0, [String](), [String]())
        for clip in Self.clips {
            switch all.find(clip.said, in: clip.readings) {
            case let .one(person): if PersonFinder.letters(person.title) == PersonFinder.letters(clip.name) { taken += 1 } else { wrong.append("\(clip.name) as \(person.title)") }
            case let .ask(people, _): if people.contains(where: { PersonFinder.letters($0.title) == PersonFinder.letters(clip.name) }) { asked += 1 }
            case .remembered, .nobody: break
            }
            // and if he is not in the contacts at all
            let others = everybody.filter { PersonFinder.letters($0.title) != PersonFinder.letters(clip.name) }
            if case let .one(person) = PersonFinder(people: others, known: [:]).find(clip.said, in: clip.readings) { absent.append("\(clip.name) as \(person.title)") }
        }
        print("taken \(taken), asked with him among the three \(asked), wrong \(wrong), taken though he is not in the contacts \(absent)")
        #expect(wrong.isEmpty)
    }
}
