import Foundation

/// A number as people say it, of any size and with a fraction: "iki yüz elli", "bin beş yüz", "üç buçuk", "2,5 milyon", "1.250".
struct Amount: Equatable {
    let value: Decimal
    /// The case ending of its last word, as in "yüze" and "250'nin". Nil for a bare number.
    let ending: String?
    let length: Int
}

extension Amount {
    /// What one word adds to a number.
    private enum Piece {
        case digits(Decimal), one(Decimal), ten(Decimal), hundred
        /// A thousand, a million, a billion.
        case size(Decimal)
        case half, comma
    }

    private static let pieces: [String: Piece] = {
        let ones = ["sifir", "bir", "iki", "uc", "dort", "bes", "alti", "yedi", "sekiz", "dokuz"]
        let tens = ["on", "yirmi", "otuz", "kirk", "elli", "altmis", "yetmis", "seksen", "doksan"]
        var pieces: [String: Piece] = ["dord": .one(4), "yuz": .hundred, "bin": .size(1_000), "milyon": .size(1_000_000), "milyar": .size(1_000_000_000), "bucuk": .half, "bucug": .half, "virgul": .comma]
        for (value, name) in ones.enumerated() { pieces[name] = .one(Decimal(value)) }
        for (index, name) in tens.enumerated() { pieces[name] = .ten(Decimal((index + 1) * 10)) }
        return pieces
    }()
    /// The longer ones first: "yirminin" is "yirmi" and "nin", and not "yirmin" and "in".
    private static let endings = ["nin", "nun", "den", "dan", "ten", "tan", "yle", "yla", "yi", "yu", "ye", "ya", "de", "da", "te", "ta", "in", "un", "le", "la", "si", "su", "i", "u", "e", "a"]

    /// "Onu üçe böl" is about what was said before, and nobody means ten by it unless he writes 10'u.
    private static let pronouns: Set<String> = ["onu", "ona", "onun", "ondan", "onda", "onla", "onunla"]

    /// The number that begins at `start`, as far as it goes.
    init?(at start: Int, in words: [Word]) {
        if start < words.count, let part = ["yarim": Decimal(string: "0.5"), "ceyrek": Decimal(string: "0.25")][words[start].plain], let part {
            self.init(value: part, ending: words[start].ending, length: 1)
            return
        }
        // what is complete, and what waits for a thousand or a million to follow
        var total: Decimal = 0, group: Decimal?
        // how large the last piece of the group was, and the last size
        var least: Decimal = 1, ceiling = Decimal.greatestFiniteMagnitude
        var ending: String?
        var at = start
        reading: while at < words.count, ending == nil, let (piece, itsEnding) = Self.piece(words[at]) {
            switch piece {
            case let .digits(value):
                guard group == nil else { break reading }
                (group, least) = (value, 1)
            case let .one(value):
                guard group == nil || least >= 10 else { break reading }
                (group, least) = ((group ?? 0) + value, 1)
            case let .ten(value):
                guard group == nil || least >= 100 else { break reading }
                (group, least) = ((group ?? 0) + value, 10)
            case .hundred:
                // nobody says "bir yüz"
                guard group.map({ least == 1 && $0 > 1 && $0 < 10 }) ?? true else { break reading }
                (group, least) = ((group ?? 1) * 100, 100)
            case let .size(size):
                // "bin" alone is one thousand, but not after another size
                guard size < ceiling, group != nil || total == 0 else { break reading }
                (total, group, ceiling) = (total + (group ?? 1) * size, nil, size)
            case .half:
                guard let whole = group else { break reading }
                (group, least) = (whole + Decimal(string: "0.5")!, 0)
            case .comma:
                guard let whole = group, let fraction = Self.fraction(at + 1, in: words) else { break reading }
                (group, least) = (whole + fraction.value, 0)
                at += fraction.length
                ending = fraction.ending
            }
            ending = ending ?? itsEnding
            at += 1
        }
        guard at > start else { return nil }
        self.init(value: total + (group ?? 0), ending: ending, length: at - start)
    }

    private static func piece(_ word: Word) -> (Piece, ending: String?)? {
        if let value = digits(word.plain) { return (.digits(value), word.ending) }
        if let piece = pieces[word.plain] { return (piece, word.ending) }
        guard word.ending == nil, !pronouns.contains(word.plain) else { return nil }
        return endings.lazy.compactMap { ending in
            word.plain.hasSuffix(ending) ? pieces[String(word.plain.dropLast(ending.count))].map { ($0, ending) } : nil
        }.first
    }

    /// "5", "sıfır beş" and "yirmi beş" after "virgül" are 0.5, 0.05 and 0.25.
    private static func fraction(_ start: Int, in words: [Word]) -> (value: Decimal, ending: String?, length: Int)? {
        var figures = "", ending: String?
        var at = start
        while at < words.count, ending == nil, let (piece, itsEnding) = piece(words[at]) {
            switch piece {
            case .digits where figures.allSatisfy { $0 == "0" } && words[at].plain.allSatisfy(\.isNumber): figures += words[at].plain
            case let .one(value) where figures.allSatisfy { $0 == "0" }: figures += "\(value)"
            case let .ten(value) where figures.allSatisfy { $0 == "0" }:
                // "yirmi beş" is 25, "yirmi" alone 20
                if at + 1 < words.count, itsEnding == nil, case let (.one(one), oneEnding)? = self.piece(words[at + 1]) {
                    figures += "\(value + one)"
                    ending = oneEnding
                    at += 1
                } else {
                    figures += "\(value)"
                }
            default: return nil
            }
            ending = ending ?? itsEnding
            at += 1
            if figures.last != "0" { break }
        }
        return figures.isEmpty ? nil : Decimal(string: "0.\(figures)").map { ($0, ending, at - start) }
    }

    /// "1.250,50" as it is written in Turkish, and "3.5" or "0.250" as a keyboard for numbers writes it.
    private static func digits(_ text: String) -> Decimal? {
        guard text.first?.isNumber == true, text.allSatisfy({ $0.isNumber || ".,".contains($0) }) else { return nil }
        let isGrouped = text.wholeMatch(of: /[1-9]\d{0,2}(\.\d{3})+(,\d+)?/) != nil
        let plain = (isGrouped ? text.replacing(".", with: "") : text).replacing(",", with: ".")
        return plain.wholeMatch(of: /\d+(\.\d+)?/) == nil ? nil : Decimal(string: plain)
    }
}

extension Turkish {
    /// "1.250,5". Of a fraction only what can still be told apart: 8,05 and 0,0012.
    static func amount(_ value: Decimal) -> String {
        var places = 2
        var small = abs(value)
        while small > 0, small < 1, places < 9 {
            small *= 10
            places += 1
        }
        return value.formatted(.number.locale(Locale(identifier: "tr_TR")).precision(.fractionLength(0...places)))
    }
}
