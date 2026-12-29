import Foundation

/// An answer that was written to be read, with headings, points and bold words: a summary, an explanation, a comparison.
public enum Markdown {
    /// One thing of a list, and how far in it stands.
    struct Point: Hashable, Sendable {
        let depth: Int
        /// "•", or which one it is.
        let mark: String
        let text: AttributedString
    }

    /// Lines that only begin with "-" are none of it: those are laid out by what they say (`AnswerRows`).
    public static func isIn(_ text: String) -> Bool {
        text.contains(/(?m)^\s*(?:#{1,6}\s+\S|```|>\s+\S|\|.+\|\s*$)/) || text.contains(/\*\*[^\s*](?:[^*\n]*[^\s*])?\*\*/)
    }

    /// What is said aloud, and shown where there is little room: what stands before the first heading or list. All of a text that is no Markdown.
    public static func opening(_ text: String) -> String {
        guard isIn(text) else { return text }
        let parts = parts(of: text)
        return parts.lazy.compactMap { if case let .text(words) = $0 { words.plain } else { nil } }.first ?? parts.first?.plain ?? ""
    }

    /// Without the signs, for other apps and for the voice. All of a text that is no Markdown.
    public static func plain(_ text: String) -> String {
        guard isIn(text) else { return text }
        let parts = parts(of: text)
        return zip(parts, [nil] + parts.map(Optional.some)).reduce(into: "") { whole, pair in
            let (part, before) = pair
            // the points of a list stay together, and with the heading above them
            if let before { whole += part.isPoint && (before.isPoint || before.isHeading) ? "\n" : "\n\n" }
            whole += part.plain
        }
    }

    /// The same as sentences, so that the voice pauses where a line ends.
    public static func aloud(_ text: String) -> String {
        guard isIn(text) else { return text }
        return plain(text).split(whereSeparator: \.isNewline).map { line in
            let line = line.trimmingPrefix(/\s*•\s+/)
            return line.last.map { ".!?:…".contains($0) } == true ? String(line) : "\(line)."
        }
        .joined(separator: " ")
    }

    /// What is left to be said of it once `opening` has been said aloud while the rest was written; all of it if it does not begin so.
    public static func aloud(_ text: String, after opening: String) -> String {
        let whole = aloud(text)
        guard !opening.isEmpty, whole.hasPrefix(opening) else { return whole }
        return whole.dropFirst(opening.count).trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// Whether it takes longer to say than somebody listens, some twenty seconds, and says more than its opening.
    public static func isLong(_ text: String) -> Bool { isIn(text) && plain(text).count > 320 && opening(text) != plain(text) }

    static func blocks(of text: String) -> [Answer.Block] {
        parts(of: text).reduce(into: []) { blocks, part in
            switch part {
            case let .heading(words): blocks.append(.heading(words.plain))
            case let .text(words): blocks.append(.text(words))
            case let .code(lines): blocks.append(.code(lines))
            case let .point(point):
                if case let .points(before)? = blocks.last { blocks[blocks.count - 1] = .points(before + [point]) } else { blocks.append(.points([point])) }
            }
        }
    }

    // MARK: line by line

    private enum Part {
        case heading(AttributedString), text(AttributedString), point(Point), code(String)

        var isPoint: Bool { if case .point = self { true } else { false } }
        var isHeading: Bool { if case .heading = self { true } else { false } }

        var plain: String {
            switch self {
            case let .heading(words), let .text(words): words.plain
            case let .point(point): "\(String(repeating: "  ", count: point.depth))\(point.mark) \(point.text.plain)"
            case let .code(lines): lines
            }
        }
    }

    private static func parts(of text: String) -> [Part] {
        var parts: [Part] = [], code: [Substring]?, header: [String]?, isAfterGap = true
        for line in text.split(omittingEmptySubsequences: false, whereSeparator: \.isNewline) {
            let words = line.trimmingCharacters(in: .whitespaces)
            if words.hasPrefix("```") {
                if let lines = code, !lines.isEmpty { parts.append(.code(lines.joined(separator: "\n"))) }
                code = code == nil ? [] : nil
                continue
            }
            if code != nil {
                code?.append(line)
                continue
            }
            let isTable = words.count > 1 && words.hasPrefix("|") && words.hasSuffix("|")
            if !isTable { header = nil }
            if words.isEmpty || words.wholeMatch(of: /(?:-\s?){3,}|(?:\*\s?){3,}|_{3,}/) != nil {
                isAfterGap = true
                continue
            }
            if isTable {
                let cells = words.dropFirst().dropLast().split(separator: "|", omittingEmptySubsequences: false).map { $0.trimmingCharacters(in: .whitespaces) }
                if cells.allSatisfy({ $0.wholeMatch(of: /:?-+:?/) != nil }) { continue }
                guard let names = header else {
                    header = cells
                    continue
                }
                // a phone is too narrow for columns: each row is a point, and says before each cell what it is
                let others = cells.indices.dropFirst().filter { !cells[$0].isEmpty }.map { names.indices.contains($0) && !names[$0].isEmpty ? "\(names[$0]): \(cells[$0])" : cells[$0] }
                parts.append(.point(Point(depth: 0, mark: "•", text: inline(([cells[0]].filter { !$0.isEmpty } + others).joined(separator: ", ")))))
            } else if let heading = words.wholeMatch(of: /#{1,6}\s+(.+?)(?:\s+#+)?/) {
                parts.append(.heading(inline(String(heading.1))))
            } else if let point = words.wholeMatch(of: /(?:[-*+•–]|(\d{1,3}[.)]))\s+(.+)/) {
                let depth = min(line.prefix(while: \.isWhitespace).reduce(0) { $0 + ($1 == "\t" ? 4 : 1) } / 2, 2)
                parts.append(.point(Point(depth: depth, mark: point.1.map(String.init) ?? "•", text: inline(String(point.2)))))
            } else {
                let words = inline(words.replacing(/^(?:>\s*)+/, with: ""))
                // a paragraph may be written over several lines
                if !isAfterGap, case let .text(before)? = parts.last { parts[parts.count - 1] = .text(before + AttributedString("\n") + words) } else { parts.append(.text(words)) }
            }
            isAfterGap = false
        }
        // one that was cut off before its end
        if let lines = code, !lines.isEmpty { parts.append(.code(lines.joined(separator: "\n"))) }
        return parts
    }

    /// Bold, italic and code. A link is only its words: what stands in an answer may come from a page of somebody else, and nobody should be led
    /// away by it.
    private static func inline(_ text: String) -> AttributedString {
        guard var words = try? AttributedString(markdown: text, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)) else { return AttributedString(text) }
        (words.link, words.imageURL) = (nil, nil)
        return words
    }
}

extension AttributedString {
    var plain: String { String(characters) }
}
