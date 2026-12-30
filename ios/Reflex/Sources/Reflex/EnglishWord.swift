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
        text = text.replacing(/\bper cent\b/.ignoresCase(), with: "percent")
        return onceEach(text.split(whereSeparator: \.isWhitespace).compactMap { piece -> EnglishWord? in
            let said = piece.trimmingCharacters(in: CharacterSet(charactersIn: ".,!?;:…\"“”()"))
            let plain = said.lowercased().replacing("'", with: "")
            // "whats the uh whats the time"; "er" may be a hospital's
            return plain.isEmpty || ["uh", "um", "erm"].contains(plain) ? nil : EnglishWord(said: said, plain: plain == "oclock" || plain == "o'clock" ? "oclock" : plain)
        })
    }

    /// Words that come twice only when somebody begins again, as in "set a set a timer".
    private static let stammered: Set<String> = ["a", "an", "the", "my", "set", "timer", "alarm", "for", "to", "at", "me", "please", "can", "you", "what", "whats", "is", "turn", "on", "off", "up", "down", "remind", "add", "in", "undo"]

    private static func onceEach(_ words: [EnglishWord]) -> [EnglishWord] {
        var kept: [EnglishWord] = []
        for word in words {
            kept.append(word)
            for length in [1, 2] where kept.count >= 2 * length {
                // "set a set an alarm"
                let said = { (words: [EnglishWord].SubSequence) in words.suffix(length).map { $0.plain == "an" && length > 1 ? "a" : $0.plain } }
                let last = said(kept[...])
                if last == said(kept.dropLast(length)), last.allSatisfy(stammered.contains) { kept.removeSubrange((kept.count - 2 * length)..<(kept.count - length)) }
            }
        }
        return kept
    }

    /// What one calls whom one asks, and what one sighs. Never taken out of a title: "buy honey".
    private static let addresses = ["bro", "mate", "dear", "sweetheart", "love", "darling", "honey", "pal", "buddy", "dude", "man", "guys", "oh", "goodness", "dear me", "oh dear", "whoops", "silly me", "excuse me"]

    /// Say nothing about what is wanted, before the request and after it.
    private static let before = phrases(addresses + [
        "hey", "hi", "hello", "yo", "ok", "okay", "so", "and", "ugh", "er", "right", "alright", "yeah", "hmm", "actually", "freefall", "please", "kindly",
        "can you", "could you", "would you", "will you", "be a dear and", "be a love and", "id like you to", "i would like you to", "i want you to", "i need you to", "ive lost track", "i have lost track",
    ])
    private static let after = phrases(["please", "thanks", "thank you", "cheers", "for me", "freefall", "would you", "will you", "ive lost track", "i have lost track"])
    /// Say nothing either where nothing is free: "call mum right now" is another reminder than "call mum".
    private static let tails = phrases(addresses + [
        "again", "at now", "now", "right now", "rn", "at the moment", "here", "on here", "on this iphone", "on my iphone", "on this phone", "on my phone", "on the phone", "on this thing",
        "cant hear a thing", "i cant hear a thing", "i cant hear", "cant hear you",
    ])
    /// The words without a name that one is called by at their end, or nil if none is there.
    static func withoutLastAddress(_ all: [EnglishWord]) -> [EnglishWord]? {
        let found = phrases(addresses).first { all.count > $0.count && all.suffix($0.count).map(\.plain) == $0 }
        return found.map { withoutCourtesies(Array(all.dropLast($0.count))) }
    }

    private static func phrases(_ all: [String]) -> [[String]] { all.map { $0.split(separator: " ").map(String.init) }.sorted { $0.count > $1.count } }

    static func withoutCourtesies(_ all: [EnglishWord]) -> [EnglishWord] {
        var left = all[...]
        while true {
            if let found = before.first(where: { left.count > $0.count && left.prefix($0.count).map(\.plain) == $0 }) {
                left = left.dropFirst(found.count)
            } else if let found = after.first(where: { left.count > $0.count && left.suffix($0.count).map(\.plain) == $0 }) {
                left = left.dropLast(found.count)
            } else if left.count > 1, left.first?.plain == "can", left.dropFirst().first?.plain != "i" {
                // "can check the time": the "you" was not heard
                left = left.dropFirst()
            } else {
                return Array(left)
            }
        }
    }

    /// For what has no title in it.
    static func withoutTails(_ all: [EnglishWord]) -> [EnglishWord] {
        // "delete please all the alarms", "in like an hour"
        var left: [EnglishWord] = []
        for word in all where word.plain != "please" && !(word.plain == "like" && left.last?.plain == "in") { left.append(word) }
        while let found = tails.first(where: { tail in
            // "around here" says where, and "from now" when
            left.count > tail.count && left.suffix(tail.count).map(\.plain) == tail
                && !(tail == ["here"] && ["near", "around"].contains(left[left.count - 2].plain) || tail == ["now"] && left[left.count - 2].plain == "from")
                // "the alarm called honey", "the Isle of Man"
                && !(addresses.contains(tail.joined(separator: " ")) && ["called", "named", "name", "of"].contains(left[left.count - tail.count - 1].plain))
        }) {
            left = withoutCourtesies(Array(left.dropLast(found.count)))
        }
        return left
    }
}

extension String {
    /// "gym" as the name of an alarm, "call the plumber" as a title.
    var withCapital: String { prefix(1).uppercased() + dropFirst() }
}

/// A pattern that a whole sentence has to fit, so that not a word of it is left over.
struct EnglishPattern: Sendable {
    /// Before something of his: "my volume", "the volume", "volume".
    static let own = "(?:(?:my|the) )?"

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
