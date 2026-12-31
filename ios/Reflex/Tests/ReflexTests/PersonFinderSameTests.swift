import Foundation
import Testing

@testable import Reflex

/// The fast way to compare a name with all contacts says the same as the plain one, whatever stands in them.
@Suite("Whom he means, compared with the plain way")
struct PersonFinderSameTests {
    /// The same numbers in every run, so that what fails once fails again.
    private struct Dice: RandomNumberGenerator {
        var state: UInt64
        mutating func next() -> UInt64 {
            state &+= 0x9E37_79B9_7F4A_7C15
            var z = state
            z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
            z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
            return z ^ (z >> 31)
        }
        mutating func happens(_ percent: Int) -> Bool { Int.random(in: 0..<100, using: &self) < percent }
    }

    /// Made up for this test, near each other on purpose.
    private static let names = [
        "Ali", "Aliye", "Can", "Cem", "Cemal", "Işıl", "Isil", "İlkka", "Ilkka", "ILGIN", "Çağrı", "Çağla", "Gökçe", "Gökçen", "Şule", "Sule", "Ömür", "Umut", "Umud", "Yağız", "Müge",
        "Jana", "Yana", "Hanna", "Hannah", "Johanna", "Yohanna", "Juliana", "Mäkelä", "Åsa", "Øyvind", "Łukasz", "Žofie", "Zoë", "Straße", "Æsa", "Œuvre", "Þóra", "Ĳsbrand", "ŉdaba", "ſofia",
        "Anne-Marie", "O'Neil", "O’Brien", "Jean--Luc", "Ali\tCan", "Ali\r\nVeli", "R2-D2", "Юлия", "Юлиана", "Андрей", "Γιώργος", "Σοφίας", "محمد", "יעל", "美咲", "さくら", "민준", "Ａｌｉ",
        "Zoe\u{308}", "S\u{327}ule", "I\u{307}lkka", "ı\u{301}nci", "A\u{30A}sa", "ﬁona", "Ali\u{A0}Can", "Ali\u{2003}Veli", "Ali\u{200D}ye", "👍", "2", "-", "×÷", "",
    ]
    private static let longNames = [
        String(repeating: "abcçdefgğ", count: 7), String(repeating: "abcçdefgğ", count: 7) + "a", String(repeating: "abcçdefgğ", count: 8), String(repeating: "Uzunisim", count: 8),
    ]
    private static let letters = Array("abcçdefgğhıijklmnoöprsştuüvyzİIâéñøłžß'- юя")

    /// The long ones seldom, because the plain way takes long for them.
    private static func name(_ dice: inout Dice) -> String { (dice.happens(2) ? longNames : names).randomElement(using: &dice) ?? "" }

    /// Heard badly: some letters changed, gone or too many.
    private static func misheard(_ name: String, _ dice: inout Dice) -> String {
        var heard = Array(name)
        for _ in 0..<Int.random(in: 0...3, using: &dice) {
            let at = Int.random(in: 0...heard.count, using: &dice), letter = letters.randomElement(using: &dice) ?? "a"
            switch Int.random(in: 0..<3, using: &dice) {
            case 0: heard.insert(letter, at: at)
            case 1 where at < heard.count: heard.remove(at: at)
            case _ where at < heard.count: heard[at] = letter
            default: break
            }
        }
        return String(heard)
    }

    private static func said(_ meant: PersonFinder.Meant) -> String {
        switch meant {
        case let .one(person): "one \(person.id) \(person.title)"
        case let .remembered(person): "remembered \(person.id) \(person.title)"
        case let .ask(people, areMore): "ask \(people.map { "\($0.id) \($0.title)" }) \(areMore)"
        case .nobody: "nobody"
        }
    }

    private static func said(_ meant: Plain.PersonFinder.Meant) -> String {
        switch meant {
        case let .one(person): "one \(person.id) \(person.title)"
        case let .remembered(person): "remembered \(person.id) \(person.title)"
        case let .ask(people, areMore): "ask \(people.map { "\($0.id) \($0.title)" }) \(areMore)"
        case .nobody: "nobody"
        }
    }

    @Test func threeThousandRequestsEndTheSame() {
        var dice = Dice(state: 20_261_231)
        var ends: [String: Int] = [:], different: [String] = []
        for book in 0..<150 {
            var fields: [(id: String, names: [String])] = (0..<Int.random(in: 0...30, using: &dice)).map { number in
                // two entries with one number, as no phone should have them
                (dice.happens(3) ? "0" : "\(number)", (0..<Int.random(in: 0...4, using: &dice)).map { _ in
                    let one = Self.name(&dice)
                    return dice.happens(20) ? "\(one) \(Self.name(&dice))" : dice.happens(20) ? Self.misheard(one, &dice) : one
                })
            }
            // of one name there are often several
            for _ in 0..<Int.random(in: 0...4, using: &dice) { if let one = fields.randomElement(using: &dice) { fields.append(("\(fields.count)", one.names)) } }
            let people = fields.map { Person(id: $0.id, title: $0.names.joined(separator: " "), names: $0.names) }
            let plain = fields.map { Plain.Person(id: $0.id, title: $0.names.joined(separator: " "), names: $0.names) }
            for request in 0..<20 {
                // one of his names, or up to five words of them in a row
                let somebody = fields.randomElement(using: &dice)?.names ?? []
                let words = somebody.joined(separator: " ").split(separator: " ").dropFirst(Int.random(in: 0...2, using: &dice)).prefix(Int.random(in: 2...5, using: &dice))
                let called = dice.happens(30) ? words.joined(separator: " ") : somebody.randomElement(using: &dice) ?? "Ali"
                let wanted = dice.happens(75) ? Self.misheard(called, &dice) : Self.name(&dice)
                let before = dice.happens(30) ? "bugün " : "", ending = dice.happens(50) ? "'i" : ""
                var readings = ["\(before)\(wanted)\(ending) ara"]
                if request.isMultiple(of: 2) { for _ in 0..<5 { readings.append("\(before)\(Self.misheard(wanted, &dice))\(ending) ara") } }
                if dice.happens(3) { readings = [] }
                var known: [String: String] = [:]
                if dice.happens(30), let key = Plain.PersonFinder.key(wanted, in: readings) { known[key] = dice.happens(90) ? fields.randomElement(using: &dice)?.id : "gone" }
                let fast = Self.said(PersonFinder(people: people, known: known).find(wanted, in: readings))
                let slow = Self.said(Plain.PersonFinder(people: plain, known: known).find(wanted, in: readings))
                ends[String(slow.prefix { $0 != " " }), default: 0] += 1
                if fast != slow || PersonFinder.key(wanted, in: readings) != Plain.PersonFinder.key(wanted, in: readings) { different.append("book \(book), \(readings): \(fast), not \(slow)") }
            }
        }
        print("requests that ended the same: \(3000 - different.count), \(ends)")
        #expect(different.isEmpty, "\(different.prefix(5))")
        // it would say little if nearly all of them were nobody
        #expect(ends.count == 4 && ends.values.allSatisfy { $0 >= 100 })
    }

    /// Every character of the table, and every two beside each other: none of them changes what becomes of the next one.
    @Test func everyPairOfPlainCharactersIsReadTheSame() {
        let plain = (Array(0..<0x80) + Array(0xC0..<0x180)).compactMap { (code: UInt32) in Unicode.Scalar(code).map(String.init) }
        var different: [String] = []
        for a in plain {
            if PersonFinder.letters(a) != Plain.PersonFinder.letters(a) { different.append(a) }
            for b in plain where PersonFinder.letters(a + b) != Plain.PersonFinder.letters(a + b) { different.append(a + b) }
        }
        #expect(plain.count == 320 && different.isEmpty, "\(different.prefix(20).map { $0.unicodeScalars.map(\.value) })")
    }

    /// The other scripts, with a plain letter on either side.
    @Test func everyOtherCharacterIsReadTheSame() {
        var different: [UInt32] = []
        for code in UInt32(0x80)..<0x3100 {
            guard let one = Unicode.Scalar(code) else { continue }
            if PersonFinder.letters("a\(one)ş") != Plain.PersonFinder.letters("a\(one)ş") { different.append(code) }
        }
        #expect(different.isEmpty, "\(different.prefix(20))")
    }

    /// Few different letters, so that nearly all are near, and lengths on both sides of 64.
    @Test func longNamesAreComparedToTheLetter() {
        var dice = Dice(state: 64)
        var different: [String] = [], near = 0
        for _ in 0..<1000 {
            let length = dice.happens(50) ? Int.random(in: 1...12, using: &dice) : Int.random(in: 58...72, using: &dice)
            let name = String((0..<length).map { _ in "abc".randomElement(using: &dice) ?? "a" })
            var heard = Array(name)
            for _ in 0..<Int.random(in: 0...(length / 3 + 1), using: &dice) {
                switch (Int.random(in: 0..<3, using: &dice), heard.indices.randomElement(using: &dice)) {
                case let (0, at?): heard[at] = "c"
                case let (1, at?): heard.remove(at: at)
                default: heard.insert("b", at: Int.random(in: 0...heard.count, using: &dice))
                }
            }
            // whether somebody else is nearer or just as near tells how far away this one is
            let others = [name, name + "a", String(name.dropFirst()), String(name.reversed())], said = String(heard)
            let fast = Self.said(PersonFinder(people: others.map { Person(id: $0, title: $0, names: [$0]) }, known: [:]).find(said, in: [said]))
            let slow = Self.said(Plain.PersonFinder(people: others.map { Plain.Person(id: $0, title: $0, names: [$0]) }, known: [:]).find(said, in: [said]))
            if slow != "nobody" { near += 1 }
            if fast != slow { different.append("\(name) heard as \(said): \(fast), not \(slow)") }
        }
        #expect(different.isEmpty, "\(different.prefix(5))")
        #expect(near > 500)
    }

    @Test func twoAreTheSameAsBefore() {
        let names = [["Ali"], ["ALİ"], ["Ali", "Ali"], ["Ali Can"], ["Ali", "Can"], ["Can", "Ali"], ["Alican"], ["A", "B", "A", "B", "A"], ["B", "A", "B", "A", "B"], ["A B A", "B A B"], [""], ["👍"], []]
        for a in names {
            for b in names {
                #expect((Person(id: "1", title: "x", names: a) == Person(id: "1", title: "x", names: b)) == (Plain.Person(id: "1", title: "x", names: a) == Plain.Person(id: "1", title: "x", names: b)), "\(a) \(b)")
            }
        }
        #expect(Person(id: "1", title: "x", names: ["Ali"]) != Person(id: "2", title: "x", names: ["Ali"]) && Person(id: "1", title: "x", names: ["Ali"]) != Person(id: "1", title: "y", names: ["Ali"]))
    }

    /// More contacts than anybody has, and the one he means is the last of them.
    @Test func amongTwentyThousandTheRightOneIsFound() {
        var dice = Dice(state: 20_000)
        let fields = (0..<20_000).map { number in (id: "\(number)", names: [Self.misheard(Self.names.randomElement(using: &dice) ?? "", &dice)]) } + [(id: "last", names: ["Quentin", "Vandevoorde"])]
        let fast = PersonFinder(people: fields.map { Person(id: $0.id, title: $0.id, names: $0.names) }, known: ["ali": "19999"])
        let slow = Plain.PersonFinder(people: fields.map { Plain.Person(id: $0.id, title: $0.id, names: $0.names) }, known: ["ali": "19999"])
        #expect(Self.said(fast.find("Quentin Vandevoorde", in: ["Quentin Vandevoorde'yi ara"])) == "one last last")
        for name in ["Kentin", "Ali", "Gökçen", "Юлия"] {
            let readings = ["\(name)'i ara", "\(name)a'yı ara", "\(name)n'ı ara", "\(name.dropFirst())'i ara", "\(name.dropLast())'i ara", "A\(name)'i ara"]
            for some in [Array(readings.prefix(1)), readings] { #expect(Self.said(fast.find(name, in: some)) == Self.said(slow.find(name, in: some)), "\(name)") }
        }
    }
}
