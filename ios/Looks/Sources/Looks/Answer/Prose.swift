import Foundation

/// Takes a text apart into its sentences and the things of its lists.
enum Prose {
    enum Piece: Hashable {
        /// `isNewLine`: it begins a paragraph.
        case sentence(String, isNewLine: Bool)
        /// One thing of a list, and which one if they are counted.
        case item(String, number: Measure?)

        var text: String {
            switch self {
            case let .sentence(text, _), let .item(text, _): text
            }
        }
    }

    static func pieces(of text: String) -> [Piece] {
        let lines = text.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        let pieces = lines.flatMap { line -> [Piece] in
            if let item = line.prefixMatch(of: /[-•*–]\s+/) { return [.item(String(line[item.range.upperBound...]), number: nil)] }
            return sentences(of: line).enumerated().map { .sentence($1, isNewLine: $0 == 0) }
        }
        // "2. Dünya Savaşı" begins with a number, too; a list has a first and a second
        let counted = pieces.map { counted($0.text) }
        guard ["1", "2"].allSatisfy({ number in counted.contains { $0?.number.number == number } }) else { return pieces }
        return zip(pieces, counted).map { piece, counted in counted.map { .item($0.rest, number: $0.number) } ?? piece }
    }

    /// "1. Soğanı doğra."
    private static func counted(_ text: String) -> (number: Measure, rest: String)? {
        guard let match = text.wholeMatch(of: /(\d{1,2})([.)])\s+(\S.*)/) else { return nil }
        return (Measure(kind: .step, before: "", number: String(match.1), after: String(match.2)), String(match.3))
    }

    /// A sentence ends at a point before a capital letter, a number or a quotation, unless the point belongs to the word before it.
    static func sentences(of text: String) -> [String] {
        var sentences: [String] = []
        var start = text.startIndex
        var nesting = Nesting()
        for index in text.indices {
            nesting.read(text[index])
            guard ".!?…".contains(text[index]) else { continue }
            var (end, after) = (text.index(after: index), nesting)
            while end < text.endIndex, "\"”»’)".contains(text[end]) {
                after.read(text[end])
                end = text.index(after: end)
            }
            // what somebody wrote stays in one piece
            guard !after.isQuoted, end < text.endIndex, text[end].isWhitespace else { continue }
            guard isBeginning(text[end...].drop(while: \.isWhitespace)) else { continue }
            if text[index] == ".", isPart(of: word(before: index, in: text[start...])), !isNamed(before: index, in: text[start...]) { continue }
            sentences.append(text[start..<end].trimmingCharacters(in: .whitespaces))
            start = end
        }
        let last = text[start...].trimmingCharacters(in: .whitespaces)
        return last.isEmpty ? sentences : sentences + [last]
    }

    /// A capital letter, a number or a quotation, and a name such as iOS, too.
    private static func isBeginning(_ text: Substring) -> Bool {
        guard let first = text.first else { return false }
        return first.isUppercase || first.isNumber || "\"“‘(-−%₺€$".contains(first) || text.dropFirst().first?.isUppercase == true
    }

    /// The number of "No: 12." or "saat 9." says which one it is, so the point after it ends the sentence.
    private static func isNamed(before index: String.Index, in text: Substring) -> Bool { text[..<index].wholeMatch(of: /(?:.*\s)?(?:[Nn]o[:.]?|[Ss]aat)\s?\d{1,2}/) != nil }

    /// "No: 12" has a colon that announces no list.
    static func isShortened(before index: String.Index, in text: String) -> Bool { isBeforeName(word(before: index, in: text[...])) }

    /// Splits at commas, but not inside of brackets and quotations.
    static func parts(of text: String, at separators: Set<Character>) -> [String] {
        var (parts, part, nesting) = ([String](), "", Nesting())
        for (index, letter) in zip(text.indices, text) {
            nesting.read(letter)
            let after = text.index(after: index)
            // the comma of 1,5 has no space after it
            if separators.contains(letter), nesting.isOutside, after == text.endIndex || text[after].isWhitespace {
                parts.append(part)
                part = ""
            } else {
                part.append(letter)
            }
        }
        return (parts + [part]).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
    }

    /// Where the colon stands that announces something. Not one inside of brackets and quotations.
    static func colon(in text: String) -> String.Index? {
        var nesting = Nesting()
        return text.indices.first { index in
            nesting.read(text[index])
            let after = text.index(after: index)
            return text[index] == ":" && nesting.isOutside && after < text.endIndex && text[after] == " "
        }
    }

    /// Whether every quotation in it has an end. One that has none came apart somewhere, and must not come apart further.
    static func isWhole(_ text: String) -> Bool {
        var nesting = Nesting()
        for letter in text { nesting.read(letter) }
        return !nesting.isQuoted
    }

    /// Whether one reads inside of brackets or a quotation.
    private struct Nesting {
        private(set) var isQuoted = false
        private var depth = 0
        private var last: Character = " "

        var isOutside: Bool { depth == 0 && !isQuoted }

        mutating func read(_ letter: Character) {
            switch letter {
            case "(": depth += 1
            case ")": depth = max(depth - 1, 0)
            case "“", "«": isQuoted = true
            case "”", "»": isQuoted = false
            // that of 55" are inches
            case "\"": if isQuoted || !last.isNumber { isQuoted.toggle() }
            default: break
            }
            last = letter
        }
    }

    // MARK: dashes

    /// "Çınar Eczanesi - 600 m" is a name and a distance. The dash of "09.00 - 18.00", "2 - 1" and "market - 120 TL" belongs to the number.
    static func isSeparator(between before: some StringProtocol, and after: some StringProtocol) -> Bool {
        guard let last = before.last(where: { !$0.isWhitespace }), let first = after.first(where: { !$0.isWhitespace }) else { return false }
        guard first.isNumber || "%₺€$£".contains(first) else { return true }
        if last.isNumber || "°%:+-–".contains(last) { return false }
        return after.trimmingCharacters(in: .whitespaces).prefixMatch(of: /[%₺€$£]|[\d.,]+(?:\s?[-–]\s?[\d.,]+)?\s?(?:TL|₺|€|\$|£|lira|avro|euro|dolar|sterlin|kuruş|°|derece)/) == nil
    }

    /// The first dash that only stands between two things.
    static func separator(in text: String) -> Range<String.Index>? {
        text.ranges(of: /\s[-–—]\s/).first { isSeparator(between: text[..<$0.lowerBound], and: text[$0.upperBound...]) }
    }

    /// Without the point at the end, which a row does not need. That of "vb." stays.
    static func withoutPoint(_ text: String) -> String {
        guard text.hasSuffix("."), !text.hasSuffix(".."), !isShort(word(before: text.index(before: text.endIndex), in: text[...])) else { return text }
        return String(text.dropLast())
    }

    private static func word(before index: String.Index, in text: Substring) -> String {
        text[..<index].split(whereSeparator: { $0.isWhitespace || "(\"“".contains($0) }).last.map(String.init) ?? ""
    }

    /// Whether the point after a word is no end of a sentence although a capital letter follows: "Dr. Ayşe", "2. Levent", "M. Kemal", "T.C.".
    private static func isPart(of word: String) -> Bool {
        isBeforeName(word) || word.wholeMatch(of: /\d{1,2}|\p{Lu}(?:\.\p{Lu})*/) != nil
    }

    private static func lowered(_ word: String) -> String { word.lowercased(with: Locale(identifier: "tr_TR")) }

    private static func isBeforeName(_ word: String) -> Bool {
        switch Language.now {
        case .turkish: beforeNames.contains(lowered(word))
        // "No. 5", but "no." ends a sentence
        case .english: word == "No" || ["dr", "mr", "mrs", "ms", "prof", "st", "ave", "blvd", "rd", "tel", "vs", "e.g", "i.e"].contains(word.lowercased())
        }
    }

    private static func isShort(_ word: String) -> Bool {
        switch Language.now {
        case .turkish: inText.contains(lowered(word))
        case .english: isBeforeName(word) || ["etc", "inc", "ltd", "jr", "sr", "a.m", "p.m", "u.s"].contains(word.lowercased())
        }
    }

    private static let beforeNames: Set<String> = [
        "dr", "prof", "doç", "av", "sn", "yrd", "öğr", "gör", "uzm", "op", "alb", "gen", "müh", "mim", "ecz", "hz", "st", "örn", "bkz", "cad", "sok", "sk", "mah", "blv", "bul", "apt", "no", "tel", "ltd",
    ]
    /// These may stand at the end of a sentence, and then the point is theirs as well.
    private static let inText: Set<String> = beforeNames.union(["vb", "vs", "vd", "şti", "dk", "sa", "yy", "a.ş", "t.c"])
}
