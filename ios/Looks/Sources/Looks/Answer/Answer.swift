import Foundation

/// What came of a request, laid out to be read: what matters most, and under a fold the rest of it row by row.
///
/// Nothing here writes a word of its own. Every word of the answer is there once, only its place is another one.
public struct Answer: Hashable, Sendable {
    /// What stands there in the largest letters. All of a short answer, and of a long one its first sentence.
    let essence: String
    /// The sentence that answers what he asked besides, where the first one does not: "yarın alarmım kurulu mu?"
    let besides: String?
    /// Nil for a short answer, of which nothing is hidden.
    let unfolded: Unfolded?
    /// Whether it was written to be read. It is shown as a whole at once then.
    let isWritten: Bool

    struct Unfolded: Hashable, Sendable {
        /// The first sentence in full. Nil where the answer begins with its list at once.
        let headline: String?
        let blocks: [Block]
    }

    enum Block: Hashable, Sendable {
        /// What the rows below it are, such as "Malzemeler".
        case heading(String)
        case rows([Row])
        case prose(String)
        /// What only a text in Markdown has: words that may be bold, points, and lines that stay as they are.
        case text(AttributedString)
        case points([Markdown.Point])
        case table(Markdown.Table)
        case code(String)
    }

    /// What a row without a time is about, where one sign says it.
    enum Topic: Hashable, Sendable { case weather, way }

    struct Row: Hashable, Sendable {
        /// In the left column of a row that has nothing else there.
        let sign: Topic?
        /// In the left column: when, how much, or which step.
        let lead: Measure?
        let title: String
        /// The second line: where, or what else there is to it.
        let detail: String?
        /// At the end of the row: how far, how much.
        let trail: Measure?
    }

    /// Up to here an answer is short.
    private static let short = 120
    /// The most letters of an essence, and of the sentence that stands above the rows.
    private static let largest = 90
    private static let longestHeadline = 160

    /// `question` is what he asked, in his words. Empty if nobody knows it.
    public init(_ text: String, to question: String) {
        self.init(text, to: question, parsed: nil)
    }

    init(_ text: String, to question: String, parsed: Markdown?) {
        // The screen trims the answer first. Leading spaces can change the depth of its first point.
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let markdown = if let parsed, parsed.text.utf8.elementsEqual(text.utf8) { parsed } else { Markdown(text) }
        isWritten = markdown.isWritten
        guard !isWritten else {
            (essence, besides, unfolded) = Self.written(markdown)
            return
        }
        let lines = text.split(whereSeparator: \.isNewline).count
        let isShort = text.count <= Self.short && lines <= 3
        guard !isShort, let folded = Self.folded(text) else {
            (essence, besides, unfolded) = (text, nil, nil)
            return
        }
        // a word that got lost on the way would be a lie, so whatever is not understood stays as it was
        let isWhole = Self.words(of: folded.under) == Self.words(of: text)
        let laid = isWhole ? folded : Self.paragraphs(of: text)
        (essence, unfolded) = laid.under.blocks.isEmpty ? (text, nil) : (laid.essence, laid.under)
        besides = laid.under.blocks.isEmpty ? nil : Self.besides(essence, in: text, question)
    }

    /// Its opening is what matters most, and everything else stays in the order in which it was written.
    private static func written(_ markdown: Markdown) -> (String, String?, Unfolded?) {
        let opening = markdown.opening
        guard opening != markdown.plain || opening.count > short else { return (opening, nil, nil) }
        let blocks = markdown.blocks
        let essence = clipped(Prose.sentences(of: opening).first ?? opening).shown
        guard case let .text(first)? = blocks.first, blocks.count > 1, first.plain.count <= longestHeadline else { return (essence, nil, Unfolded(headline: nil, blocks: blocks)) }
        return (essence, nil, Unfolded(headline: withoutColon(first.plain), blocks: Array(blocks.dropFirst())))
    }

    private static let yesOrNo = Pattern(/\s[Mm][ıiuü](?:y[ıiuü]m|s[ıiuü]n|y[ıiuü]z)?\s*$/)

    /// Of several questions the first sentence often answers only one. A question that wants a yes or a no is answered by whichever sentence
    /// uses its words.
    private static func besides(_ essence: String, in text: String, _ question: String) -> String? {
        let clauses = question.split(whereSeparator: { ",?".contains($0) }).flatMap { $0.split(separator: " ve ") }
        guard clauses.count > 1 else { return nil }
        let sentences = Prose.pieces(of: text).dropFirst().compactMap { piece in if case let .sentence(text, _) = piece, text.count <= largest { text } else { nil } }
        return clauses.lazy.compactMap { clause -> String? in
            guard yesOrNo.contains(clause) else { return nil }
            let asked = stems(of: String(clause))
            guard stems(of: essence).intersection(asked).count < 2 else { return nil }
            return sentences.first { stems(of: $0).intersection(asked).count > 1 }
        }.first
    }

    /// Turkish words change at their end, so "alarmım" and "alarmın" are the same up to there.
    private static func stems(of text: String) -> Set<String> {
        Set(text.lowercased(with: Locale(identifier: "tr_TR")).split { !$0.isLetter }.filter { $0.count >= 4 }.map { String($0.prefix(5)) })
    }

    // MARK: what stands above the fold

    private typealias Folded = (essence: String, under: Unfolded)

    private static func folded(_ text: String) -> Folded? {
        let pieces = Prose.pieces(of: text)
        guard case let .sentence(first, _)? = pieces.first else {
            // it begins with a list, so there is no sentence that says what it is about
            return pieces.isEmpty ? nil : (clipped(pieces.map(\.text).joined(separator: ", ")).shown, Unfolded(headline: nil, blocks: AnswerRows.blocks(of: pieces)))
        }
        let others = Array(pieces.dropFirst())
        if let (label, rows) = AnswerRows.list(in: first) {
            // "Yarın" alone would say nothing
            let essence = label.split(separator: " ").count > 2 ? label : clipped(first).shown
            return (essence, Unfolded(headline: label, blocks: joined([.rows(rows)], AnswerRows.blocks(of: others))))
        }
        // one appointment is not what an answer is about if the next sentence is another one
        if AnswerRows.isTimed(first), let second = others.first, AnswerRows.isTimed(second.text) {
            return (clipped(first).shown, Unfolded(headline: nil, blocks: AnswerRows.blocks(of: pieces)))
        }
        let (head, rest) = headline(first, others)
        guard head.count > longestHeadline else {
            return (clipped(head).shown, Unfolded(headline: withoutColon(head), blocks: AnswerRows.blocks(of: rest)))
        }
        let cut = clipped(head)
        return (cut.shown, Unfolded(headline: cut.shown, blocks: joined([.prose("… \(cut.rest)")], AnswerRows.blocks(of: rest))))
    }

    /// "Evet." says too little for itself, so the sentence after it comes along.
    private static func headline(_ first: String, _ others: [Prose.Piece]) -> (String, [Prose.Piece]) {
        guard first.count < 14, case let .sentence(second, false)? = others.first, first.count + second.count < largest, AnswerRows.rows(of: second) == nil else { return (first, others) }
        return ("\(first) \(second)", Array(others.dropFirst()))
    }

    private static func paragraphs(of text: String) -> Folded {
        let cut = clipped(text)
        return (cut.shown, Unfolded(headline: nil, blocks: text.split(whereSeparator: \.isNewline).map { .prose(String($0)) }))
    }

    /// Rows that follow each other belong into one list.
    private static func joined(_ first: [Block], _ second: [Block]) -> [Block] {
        guard case let .rows(above)? = first.last, case let .rows(below)? = second.first else { return first + second }
        return first.dropLast() + [.rows(above + below)] + second.dropFirst()
    }

    /// Cuts a long sentence where it takes a breath, or else between two words.
    private static func clipped(_ text: String) -> (shown: String, rest: String) {
        guard text.count > largest else { return (withoutColon(text), "") }
        let start = text.prefix(largest)
        let breaths = start.indices.filter { ",;:".contains(start[$0]) && text[text.index(after: $0)...].first?.isWhitespace == true && start.distance(from: start.startIndex, to: $0) >= 30 }
        guard let end = breaths.last ?? start.lastIndex(where: \.isWhitespace) else { return ("\(start)…", String(text.dropFirst(largest))) }
        let isBreath = breaths.last != nil
        let head = text[..<end], rest = text[(isBreath ? text.index(after: end) : end)...]
        return ("\(head)…", rest.trimmingCharacters(in: .whitespaces))
    }

    private static func withoutColon(_ text: String) -> String { text.hasSuffix(":") ? String(text.dropLast()) : text }

    // MARK: nothing gets lost

    private static let bullet = Pattern(/^[-•*–]\s+/)
    private static let looseDash = Pattern(/(?:^|\s)[-–+](?=\s)/)

    /// Every word in it, in the order of the alphabet, because its place may be another one. Signs between words are no words, but a dash that
    /// belongs to a number is one.
    static func words(of text: String) -> [String] {
        text.split(whereSeparator: \.isNewline).flatMap { line in
            let line = bullet.removed(from: line).replacing("…", with: " ")
            let dashes = looseDash.ranges(in: line).filter { !Prose.isSeparator(between: "." + line[..<$0.lowerBound], and: line[$0.upperBound...]) }
            return dashes.map { _ in "-" } + line.split(whereSeparator: \.isWhitespace)
                .map { $0.trimmingCharacters(in: CharacterSet(charactersIn: ".,;:()•*\"“”«»")) }
                .filter { !$0.isEmpty && !["-", "–", "—", "+", "/"].contains($0) }
        }
        .sorted()
    }

    static func words(of unfolded: Unfolded) -> [String] {
        words(of: ([unfolded.headline ?? ""] + unfolded.blocks.map(\.text)).joined(separator: " "))
    }
}

extension Answer.Unfolded {
    /// So many rows and paragraphs are under the fold.
    var lines: Int {
        blocks.reduce(0) { lines, block in
            switch block {
            case .heading: lines
            case .prose, .text, .code: lines + 1
            case let .points(points): lines + points.count
            case let .table(table): lines + table.rows.count
            case let .rows(rows): lines + rows.count
            }
        }
    }
}

extension Answer.Block {
    var text: String {
        switch self {
        case let .heading(text), let .prose(text), let .code(text): text
        case let .text(text): text.plain
        case let .points(points): points.map(\.text.plain).joined(separator: " ")
        case let .table(table): table.points.map(\.text.plain).joined(separator: " ")
        case let .rows(rows): rows.map(\.text).joined(separator: " ")
        }
    }
}

extension Answer.Row {
    var text: String { [lead?.text, title, detail, trail?.text].compactMap(\.self).joined(separator: " ") }
}
