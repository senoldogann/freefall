import Foundation

/// Somebody in the owner's contacts, as far as it takes to understand whom he means.
public struct Person: Equatable, Sendable {
    public let id: String
    /// As the contacts show him.
    public let title: String
    /// The letters of all words of his names, one after the other, with nothing between them.
    fileprivate let letters: [UInt8]
    fileprivate let words: [Word]

    /// One word of his names.
    fileprivate struct Word: Equatable {
        /// Where it ends in `letters`. It begins where the one before it ends.
        let end: Int
        /// Which of the 26 letters are in it, one bit for each.
        let used: UInt32
    }

    /// Nobody is called by more words of his name than these.
    private static let mostWords = 4

    /// `names` are first name, family name, nickname, and how the owner wrote that these are said.
    public init(id: String, title: String, names: [String]) {
        self.id = id
        self.title = title
        var (letters, words, used) = ([UInt8](), [Word](), UInt32(0))
        letters.reserveCapacity(names.reduce(0) { $0 + $1.utf8.count })
        words.reserveCapacity(names.count)
        func add(_ letter: UInt8) {
            letters.append(letter)
            used |= PersonFinder.bit(letter)
        }
        func endWord() {
            // no bit: no letter came since the last word
            guard used != 0 else { return }
            words.append(Word(end: letters.count, used: used))
            used = 0
        }
        for name in names where !name.isEmpty {
            if PersonFinder.isPlain(name) {
                PersonFinder.eachPlain(name) { code in
                    // white space as `Character.isWhitespace` has it, and the hyphen
                    if code == 0x20 || code == 0x2D || (0x09...0x0D).contains(code) { endWord() } else { PersonFinder.eachLetter(of: code, add) }
                }
            } else {
                for word in name.split(whereSeparator: { $0.isWhitespace || $0 == "-" }) {
                    PersonFinder.letters(String(word)).utf8.forEach(add)
                    endWord()
                }
            }
            endWord()
        }
        (self.letters, self.words) = (letters, words)
    }

    /// All he may be called by: every word of his names, and those that stand in a row. "Ali Can" is called Ali as well.
    /// `body` gets where the name stands in `letters`, and which letters are in it.
    @inline(__always) fileprivate func eachName(_ body: (Range<Int>, UInt32) -> Void) {
        var start = 0
        for first in words.indices {
            var used: UInt32 = 0
            for word in words[first..<min(first + Self.mostWords, words.count)] {
                used |= word.used
                body(start..<word.end, used)
            }
            start = words[first].end
        }
    }

    /// Two are the same if they may be called by the same names, however often and in whichever order these came.
    public static func == (a: Person, b: Person) -> Bool {
        a.id == b.id && a.title == b.title && (a.letters == b.letters && a.words == b.words || a.names == b.names)
    }

    private var names: Set<ArraySlice<UInt8>> {
        var all: Set<ArraySlice<UInt8>> = []
        eachName { range, _ in all.insert(letters[range]) }
        return all
    }
}

/// Whom the owner means by a name, although the recognizer writes foreign names as they sound to it.
///
/// There is no rule in it for any language, on purpose. On 2026-12-26, 239 first names of twelve countries from a public list, each said by a voice
/// of its own language and by a Turkish one: costs learned from half of the languages found fewer people in the other half than counting letters
/// does (205 instead of 237 of 478). What did help are the other readings of the recognizer. And a name that was heard to the letter was
/// still somebody else 6 times with 60 contacts, so nobody is taken without a question who has a neighbour that sounds alike.
public struct PersonFinder: Sendable {
    public enum Meant: Equatable, Sendable {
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

    public init(people: [Person], known: [String: String]) {
        self.people = people
        self.known = known
    }

    /// `name` as it stands in the first of the readings, with or without its ending. The others are what the recognizer took into account.
    public func find(_ name: String, in readings: [String]) -> Meant {
        let said = Self.heard(name, in: readings)
        guard let first = said.first else { return .nobody }
        let heard = said.map(Heard.init)
        let before = known[first].flatMap { id in people.first { $0.id == id } }
        var near: [(Person, distance: Double)] = []
        for person in people {
            let distance = Self.distance(of: person, from: heard)
            if distance <= Self.far { near.append((person, distance)) }
        }
        near.sort { $0.distance < $1.distance }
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
    public static func key(_ name: String, in readings: [String]) -> String? { heard(name, in: readings).first }

    // MARK: letters

    /// Only letters, without accents and in Latin script, however the contacts write them.
    static func letters(_ text: String) -> String {
        guard isPlain(text) else { return transliterated(text) }
        var letters: [UInt8] = []
        eachPlain(text) { eachLetter(of: $0) { letters.append($0) } }
        return String(decoding: letters, as: UTF8.self)
    }

    /// The same for any script. It takes some microseconds for each word.
    private static func transliterated(_ text: String) -> String {
        let latin = text.replacingOccurrences(of: "ı", with: "i").applyingTransform(.toLatin, reverse: false) ?? text
        let plain = latin.folding(options: [.diacriticInsensitive, .caseInsensitive, .widthInsensitive], locale: posix)
        return String(plain.unicodeScalars.filter { ("a"..."z").contains($0) }.map(Character.init))
    }

    private static let posix = Locale(identifier: "en_US_POSIX")

    /// What `transliterated` makes of each character up to U+017F, asked once: up to two letters, the first in the low byte, and 0 for none.
    /// None of these characters changes what becomes of its neighbours, as a combining mark would (`PersonFinderSameTests` tries every pair).
    private static let plainLetters: [UInt16] = (0..<0x180).map { (code: UInt32) in
        Unicode.Scalar(code).map { transliterated(String($0)).utf8.prefix(2).reversed().reduce(0) { $0 << 8 | UInt16($1) } } ?? 0
    }

    /// Whether all of it is ASCII or one of U+00C0 to U+017F, where the letters of most of Europe are.
    fileprivate static func isPlain(_ text: String) -> Bool {
        // in UTF-8 those two hundred begin with C3, C4 or C5, and what follows is below C0
        text.utf8.allSatisfy { $0 < 0xC0 || (0xC3...0xC5).contains($0) }
    }

    /// Calls `body` with the number of each character of a text that is plain.
    @inline(__always) fileprivate static func eachPlain(_ text: String, _ body: (Int) -> Void) {
        var lead = 0
        for byte in text.utf8 {
            switch byte {
            case ..<0x80: body(Int(byte))
            // five bits in the first byte and six in the second
            case 0xC0...: lead = Int(byte & 0x1F) << 6
            default: body(lead | Int(byte & 0x3F))
            }
        }
    }

    @inline(__always) fileprivate static func eachLetter(of code: Int, _ body: (UInt8) -> Void) {
        var letters = plainLetters[code]
        while letters != 0 {
            body(UInt8(truncatingIfNeeded: letters))
            letters >>= 8
        }
    }

    /// One bit for each of the 26 letters.
    @inline(__always) fileprivate static func bit(_ letter: UInt8) -> UInt32 { 1 << UInt32(letter - 0x61) }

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

    /// What was heard in the place of the name, made ready to be compared with everybody.
    private struct Heard {
        let letters: [UInt8]
        let used: UInt32
        /// For each of the 26 letters the places where it stands. Empty if there are more letters than bits.
        let places: [UInt64]

        init(_ text: String) {
            letters = Array(text.utf8)
            used = letters.reduce(0) { $0 | PersonFinder.bit($1) }
            guard letters.count <= UInt64.bitWidth else { places = []; return }
            var places = [UInt64](repeating: 0, count: 26)
            for (at, letter) in letters.enumerated() { places[Int(letter - 0x61)] |= 1 << UInt64(at) }
            self.places = places
        }
    }

    /// Right up to `far`. Whoever is further away only gets something above it.
    private static func distance(of person: Person, from heard: [Heard]) -> Double {
        var nearest = 1.0
        person.eachName { range, used in
            for (rank, heard) in heard.enumerated() {
                let longest = max(range.count, heard.letters.count), most = far * Double(longest)
                // so many letters more or fewer are too far away already
                guard Double(abs(range.count - heard.letters.count)) <= most else { continue }
                // and each letter that only one of the two has is one change at least
                guard Double(max((used & ~heard.used).nonzeroBitCount, (heard.used & ~used).nonzeroBitCount)) <= most else { continue }
                nearest = min(nearest, Double(changes(person.letters[range], heard)) / Double(longest) + doubt * Double(rank))
            }
        }
        return nearest
    }

    /// How many letters have to change. Up to 64 letters, a whole row of the table is two numbers: Myers, "A fast bit-vector algorithm for approximate
    /// string matching", 1999, as Hyyrö wrote it down for two whole words in 2003.
    private static func changes(_ name: ArraySlice<UInt8>, _ heard: Heard) -> Int {
        guard !heard.places.isEmpty else { return changes(name, heard.letters) }
        // where the table goes up and down by one from one letter of what was heard to the next
        var (rises, falls, count) = (UInt64.max, UInt64(0), heard.letters.count)
        let last = UInt64(1) << UInt64(count - 1)
        for letter in name {
            let same = heard.places[Int(letter - 0x61)]
            let either = same | falls
            let across = (((same & rises) &+ rises) ^ rises) | same
            var (more, fewer) = (falls | ~(across | rises), rises & across)
            if more & last != 0 { count += 1 }
            if fewer & last != 0 { count -= 1 }
            more = more << 1 | 1
            fewer <<= 1
            rises = fewer | ~(either | more)
            falls = more & either
        }
        return count
    }

    private static func changes(_ a: ArraySlice<UInt8>, _ b: [UInt8]) -> Int {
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
        return row[b.count]
    }
}
