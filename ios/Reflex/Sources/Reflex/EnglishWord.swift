import Foundation

/// A word of an English sentence, as it was said and as it is compared: small, and without apostrophes, so that "what's" and "whats",
/// which speech recognition writes too, are one.
struct EnglishWord {
    let said: String
    let plain: String

    /// Splits a sentence, and writes apart what is written together: "7pm", "p.m.", "twenty-five", "$5", "40%".
    static func list(_ sentence: String) -> [EnglishWord] {
        var text = sentence.replacing("’", with: "'")
        // each of these can only change a sentence that has such a sign in it, and reading it for nothing takes longer than all the rest
        if text.contains("-") { text = text.replacing(/(\p{L})-(?=\p{L})/) { "\($0.1) " } }
        if text.contains(".") { text = text.replacing(/\b([ap])\.m\b\.?/.ignoresCase()) { "\($0.1)m " } }
        if text.contains(where: { $0.isNumber || "$€£%°+×÷*=".contains($0) }) {
            text = text.replacing(/(\d)\s*([ap])\s?\.\s?m\b\.?/.ignoresCase()) { "\($0.1) \($0.2)m " }
            text = text.replacing(/(\d)(am|pm)\b/.ignoresCase()) { "\($0.1) \($0.2)" }
            // 1,250 is one number
            text = text.replacing(/(\d),(?=\d{3}(?!\d))/) { "\($0.1)" }
            text = text.replacing(/([$€£])\s?(\d+(?:\.\d+)?)/) { "\($0.2) \(["$": "dollars", "€": "euros", "£": "pounds"][String($0.1)] ?? "") " }
            text = text.replacing("%", with: " percent ").replacing("°", with: " degrees ")
            text = text.replacing(/[+×÷*=]/) { " \($0.0) " }
            text = text.replacing(/(\d)\s?x\s?(?=\d)/) { "\($0.1) x " }
        }
        return text.split(whereSeparator: \.isWhitespace).compactMap { piece in
            let said = piece.trimmingCharacters(in: CharacterSet(charactersIn: ".,!?;:…\"“”()"))
            let plain = said.lowercased().replacing("'", with: "")
            return plain.isEmpty ? nil : EnglishWord(said: said, plain: plain == "oclock" || plain == "o'clock" ? "oclock" : plain)
        }
    }

    /// Say nothing about what is wanted, before the request and after it.
    private static let before = ["hey", "hi", "hello", "ok", "okay", "so", "um", "uh", "oh", "right", "freefall", "please", "kindly", "can you", "could you", "would you", "will you", "id like you to", "i would like you to", "i want you to", "i need you to"]
    private static let after = ["please", "thanks", "thank you", "cheers", "for me", "freefall"]

    static func withoutCourtesies(_ all: [EnglishWord]) -> [EnglishWord] {
        var left = all[...]
        let plain = { (slice: ArraySlice<EnglishWord>) in slice.map(\.plain).joined(separator: " ") }
        while let found = before.lazy.map({ $0.split(separator: " ") }).first(where: { left.count > $0.count && plain(left.prefix($0.count)) == $0.joined(separator: " ") }) {
            left = left.dropFirst(found.count)
        }
        while let found = after.lazy.map({ $0.split(separator: " ") }).first(where: { left.count > $0.count && plain(left.suffix($0.count)) == $0.joined(separator: " ") }) {
            left = left.dropLast(found.count)
        }
        return Array(left)
    }
}

extension String {
    /// "gym" as the name of an alarm, "call the plumber" as a title.
    var withCapital: String { prefix(1).uppercased() + dropFirst() }
}

/// A pattern that a whole sentence has to fit, so that not a word of it is left over.
struct EnglishPattern: Sendable {
    private let expression: NSRegularExpression

    /// The patterns are written here and are tried by every test, so one that cannot be read is a mistake in this package.
    init(_ pattern: String) { expression = try! NSRegularExpression(pattern: "^(?:\(pattern))$") }

    /// The words of the named groups, by their places in the sentence: `words` is what was joined by spaces.
    func match(_ text: String) -> Match? {
        expression.firstMatch(in: text, range: NSRange(text.startIndex..., in: text)).map { Match(result: $0, text: text) }
    }

    struct Match {
        fileprivate let result: NSTextCheckingResult
        fileprivate let text: String

        subscript(name: String) -> String? {
            Range(result.range(withName: name), in: text).map { String(text[$0]) }
        }

        /// Which words of the sentence the group holds.
        func places(_ name: String) -> Range<Int>? {
            guard let range = Range(result.range(withName: name), in: text) else { return nil }
            let start = text[..<range.lowerBound].count { $0 == " " }
            return start..<(start + text[range].split(separator: " ").count)
        }
    }
}
