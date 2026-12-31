import Foundation

@testable import Reflex

/// `PersonFinder` as it was until 2026-12-31, word for word: slow, and what the fast one has to agree with (`PersonFinderSameTests`).
enum Plain {
    /// Somebody in the owner's contacts, as far as it takes to understand whom he means.
    struct Person: Equatable, Sendable {
        let id: String
        /// As the contacts show him.
        let title: String
        /// All he may be called by: every word of his names, and those that stand in a row. "Ali Can" is called Ali as well.
        let names: Set<String>

        /// Nobody is called by more words of his name than these.
        private static let mostWords = 4

        /// `names` are first name, family name, nickname, and how the owner wrote that these are said.
        init(id: String, title: String, names: [String]) {
            self.id = id
            self.title = title
            let words = names.flatMap { $0.split { $0.isWhitespace || $0 == "-" } }.map { PersonFinder.letters(String($0)) }.filter { !$0.isEmpty }
            self.names = Set(words.indices.flatMap { start in (1...Self.mostWords).map { words[start...].prefix($0).joined() } })
        }
    }

    /// Whom the owner means by a name, although the recognizer writes foreign names as they sound to it.
    ///
    /// There is no rule in it for any language, on purpose. On 2026-12-26, 239 first names of twelve countries from a public list, each said by a voice
    /// of its own language and by a Turkish one: costs learned from half of the languages found fewer people in the other half than counting letters
    /// does (205 instead of 237 of 478). What did help are the other readings of the recognizer. And a name that was heard to the letter was
    /// still somebody else 6 times with 60 contacts, so nobody is taken without a question who has a neighbour that sounds alike.
    struct PersonFinder: Sendable {
        enum Meant: Equatable, Sendable {
            case one(Person)
            /// The one he said yes to when the same was heard before, although the contacts write him otherwise. Right as long as he does not say it again.
            case remembered(Person)
            /// The likely ones, the nearest first. Only the owner can say. `areMore`: others are called just the same, too many to ask about each.
            case ask([Person], areMore: Bool)
            case nobody
        }

        private let people: [Person]
        /// What the owner said yes to: what was heard, and the number of whom he meant.
        private let known: [String: String]

        /// Of a name this much may be different, as a share of its letters: one of three, two of six. Further away it is another name, and to be asked about it
        /// is worse than to hear that nobody is called like that. With the names of the test and 60 contacts, somebody who is not in them led to a question
        /// about others 435 times of 478 at 0.6 and 126 times at 0.35, while the right one was asked about 351 and 278 times.
        private static let far = 0.35
        /// Whoever is nearer than this to the one that was heard could have been meant as well.
        private static let neighbour = 0.3
        /// What a reading loses for every one that the recognizer thought more likely.
        private static let doubt = 0.03
        private static let mostReadings = 6
        private static let mostAsked = 3

        init(people: [Person], known: [String: String]) {
            self.people = people
            self.known = known
        }

        /// `name` as it stands in the first of the readings, with or without its ending. The others are what the recognizer took into account.
        func find(_ name: String, in readings: [String]) -> Meant {
            let heard = Self.heard(name, in: readings)
            guard let first = heard.first else { return .nobody }
            let before = known[first].flatMap { id in people.first { $0.id == id } }
            let near = people.map { person in (person, distance: Self.distance(of: person, from: heard)) }.filter { $0.distance <= Self.far }.sorted { $0.distance < $1.distance }
            if let before {
                let others = near.map(\.0).filter { $0.id != before.id }
                // of two called Ali he may mean the other one today, so the last one is only asked about first
                let own = Self.distance(of: before, from: heard)
                let doubles = near.count { $0.0.id != before.id && ($0.distance == 0 || $0.distance == own) }
                guard doubles > 0 else { return .remembered(before) }
                return doubles < Self.mostAsked ? .ask(Array(([before] + others).prefix(Self.mostAsked)), areMore: false) : .ask([before], areMore: true)
            }
            guard let nearest = near.first else { return .nobody }
            guard near.count(where: { $0.distance == nearest.distance }) <= Self.mostAsked else { return .ask([], areMore: true) }
            let isAlone = near.dropFirst().allSatisfy { $0.distance - nearest.distance >= Self.neighbour }
            return nearest.distance == 0 && isAlone ? .one(nearest.0) : .ask(near.prefix(Self.mostAsked).map(\.0), areMore: false)
        }

        /// Under this he is remembered once the owner has said yes.
        static func key(_ name: String, in readings: [String]) -> String? { heard(name, in: readings).first }

        /// Only letters, without accents and in Latin script, however the contacts write them.
        static func letters(_ text: String) -> String {
            let latin = text.replacingOccurrences(of: "ı", with: "i").applyingTransform(.toLatin, reverse: false) ?? text
            let plain = latin.folding(options: [.diacriticInsensitive, .caseInsensitive, .widthInsensitive], locale: Locale(identifier: "en_US_POSIX"))
            return String(plain.unicodeScalars.filter { ("a"..."z").contains($0) }.map(Character.init))
        }

        // MARK: what was heard

        /// What stands in the place of the name in each reading, the likeliest first.
        private static func heard(_ name: String, in readings: [String]) -> [String] {
            let wanted = split(name).map(letters).filter { !$0.isEmpty }
            guard !wanted.isEmpty else { return [] }
            let sentences = readings.prefix(mostReadings).map(split)
            var found = [wanted.joined()]
            guard let first = sentences.first, let start = place(of: wanted, in: first) else { return found }
            let after = first.count - start - wanted.count
            for sentence in sentences.dropFirst() where sentence.count > start + after {
                let there = sentence[start..<(sentence.count - after)].map(letters).joined()
                if !there.isEmpty, !found.contains(there) { found.append(there) }
            }
            return found
        }

        private static func place(of wanted: [String], in sentence: [String]) -> Int? {
            let words = sentence.map(letters)
            return words.indices.first { start in start + wanted.count <= words.count && zip(words[start...], wanted).allSatisfy { $0.hasPrefix($1) } }
        }

        /// The words without their endings. An ending follows an apostrophe in small letters, as in "Ali'yi"; that of "O'Neil" belongs to the name.
        private static func split(_ sentence: String) -> [String] {
            sentence.split(whereSeparator: \.isWhitespace).map { word in
                guard let mark = word.lastIndex(where: { "'’‘`".contains($0) }), word[word.index(after: mark)...].first?.isLowercase == true, word[..<mark].count > 1 else { return String(word) }
                return String(word[..<mark])
            }
        }

        // MARK: how near

        private static func distance(of person: Person, from heard: [String]) -> Double {
            heard.enumerated().flatMap { rank, heard in
                // so many letters more or fewer are too far away already
                person.names.lazy.filter { Double(abs($0.utf8.count - heard.utf8.count)) <= far * Double(max($0.utf8.count, heard.utf8.count)) }.map { share($0, heard) + doubt * Double(rank) }
            }.min() ?? 1
        }

        /// How many letters have to change, as a share of the longer one.
        static func share(_ a: String, _ b: String) -> Double {
            let (a, b) = (Array(a.utf8), Array(b.utf8))
            guard !a.isEmpty, !b.isEmpty else { return 1 }
            var row = Array(0...b.count)
            for (i, x) in a.enumerated() {
                var before = row[0]
                row[0] = i + 1
                for (j, y) in b.enumerated() {
                    let changed = before + (x == y ? 0 : 1)
                    before = row[j + 1]
                    row[j + 1] = min(changed, before + 1, row[j] + 1)
                }
            }
            return Double(row[b.count]) / Double(max(a.count, b.count))
        }
    }
}
