import Foundation

/// An answer that was written to be read, with headings, points and bold words: a summary, an explanation, a comparison.
public struct Markdown: Sendable {
    public let text: String
    public let opening: String
    public let plain: String
    private let parts: [Part]?

    public init(_ text: String) {
        self.text = text
        guard Self.isIn(text) else {
            (parts, opening, plain) = (nil, text, text)
            return
        }
        let parts = Self.parts(of: text)
        self.parts = parts
        opening = Self.opening(of: parts)
        plain = Self.plain(of: parts)
    }

    var isWritten: Bool { parts != nil }

    /// One thing of a list, and how far in it stands.
    struct Point: Hashable, Sendable {
        let depth: Int
        /// "•", or which one it is.
        let mark: String
        let text: AttributedString

        var plain: String { "\(String(repeating: "  ", count: depth))\(mark) \(text.plain)" }
    }

    /// What is compared by the same points. A row may have fewer cells than there are names.
    struct Table: Hashable, Sendable {
        let names: [AttributedString]
        let rows: [[AttributedString]]

        /// The same without columns, for the voice, for other apps and for very large letters: each row says before a cell what it is.
        var points: [Point] {
            rows.map { row in
                let others = row.enumerated().dropFirst().filter { !$0.element.plain.isEmpty }.map { at, cell in
                    names.indices.contains(at) && !names[at].plain.isEmpty ? names[at] + AttributedString(": ") + cell : cell
                }
                let cells = row.prefix(1).filter { !$0.plain.isEmpty } + others
                return Point(depth: 0, mark: "•", text: cells.dropFirst().reduce(cells.first ?? AttributedString()) { $0 + AttributedString(", ") + $1 })
            }
        }
    }

    /// Lines that only begin with "-" are none of it: those are laid out by what they say (`AnswerRows`).
    public static func isIn(_ text: String) -> Bool {
        text.contains(/(?m)^\s*(?:#{1,6}\s+\S|```|>\s+\S|\|.+\|\s*$)/) || text.contains(/\*\*[^\s*](?:[^*\n]*[^\s*])?\*\*/)
    }

    /// What is said aloud, and shown where there is little room: what stands before the first heading or list. All of a text that is no Markdown.
    public static func opening(_ text: String) -> String {
        guard isIn(text) else { return text }
        return opening(of: parts(of: text))
    }

    private static func opening(of parts: [Part]) -> String {
        if let words = parts.lazy.compactMap({ if case let .text(words) = $0 { words.plain } else { nil } }).first { return words }
        // of a table as of a list only the first line
        if case let .table(table)? = parts.first { return table.points.first?.plain ?? "" }
        return parts.first?.plain ?? ""
    }

    /// Without the signs, for other apps and for the voice. All of a text that is no Markdown.
    public static func plain(_ text: String) -> String {
        guard isIn(text) else { return text }
        return plain(of: parts(of: text))
    }

    private static func plain(of parts: [Part]) -> String {
        var whole = ""
        var before: Part?
        for part in parts {
            // the points of a list stay together, and with the heading above them
            if let before { whole += part.isList && (before.isList || before.isHeading) ? "\n" : "\n\n" }
            whole += part.plain
            before = part
        }
        return whole
    }

    /// The same as sentences, so that the voice pauses where a line ends.
    public static func aloud(_ text: String) -> String { Markdown(text).aloud }

    public var aloud: String {
        guard isWritten else { return text }
        let bullet = /\s*•\s+/
        return plain.split(whereSeparator: \.isNewline).map { line in
            let line = line.trimmingPrefix(bullet)
            return line.last.map { ".!?:…".contains($0) } == true ? String(line) : "\(line)."
        }
        .joined(separator: " ")
    }

    /// What is left to be said of it once `opening` has been said aloud while the rest was written; all of it if it does not begin so.
    public static func aloud(_ text: String, after opening: String) -> String {
        Markdown(text).aloud(after: opening)
    }

    public func aloud(after opening: String) -> String {
        let whole = aloud
        guard !opening.isEmpty, whole.hasPrefix(opening) else { return whole }
        return whole.dropFirst(opening.count).trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// Whether it takes longer to say than somebody listens, some twenty seconds, and says more than its opening.
    public static func isLong(_ text: String) -> Bool { Markdown(text).isLong }

    public var isLong: Bool { isWritten && plain.count > 320 && opening != plain }

    /// One block of a Markdown answer.
    enum Block: Hashable, Sendable {
        case heading(String)
        case text(AttributedString)
        case points([Point])
        case table(Table)
        case code(String)

        var text: String {
            switch self {
            case let .heading(text), let .code(text): text
            case let .text(text): text.plain
            case let .points(points): points.map(\.text.plain).joined(separator: " ")
            case let .table(table): table.points.map(\.text.plain).joined(separator: " ")
            }
        }
    }

    var blocks: [Block] { parts.map(Self.blocks(of:)) ?? [] }

    /// What a text is made of, whether or not it has signs enough to be taken for Markdown: in a chat everything the agent tells is.
    static func blocks(in text: String) -> [Block] { blocks(of: parts(of: text)) }

    private static func blocks(of parts: [Part]) -> [Block] {
        var blocks: [Block] = []
        var points: [Point] = []
        for part in parts {
            if !points.isEmpty, !part.isPoint {
                blocks.append(.points(points))
                points = []
            }
            switch part {
            case let .heading(words): blocks.append(.heading(words.plain))
            case let .text(words): blocks.append(.text(words))
            case let .code(lines): blocks.append(.code(lines))
            case let .table(table): blocks.append(.table(table))
            case let .point(point): points.append(point)
            }
        }
        if !points.isEmpty { blocks.append(.points(points)) }
        return blocks
    }

    // MARK: line by line

    private enum Part: Sendable {
        case heading(AttributedString), text(AttributedString), point(Point), table(Table), code(String)

        var isList: Bool {
            switch self {
            case .point, .table: true
            case .heading, .text, .code: false
            }
        }
        var isPoint: Bool { if case .point = self { true } else { false } }
        var isHeading: Bool { if case .heading = self { true } else { false } }

        var plain: String {
            switch self {
            case let .heading(words), let .text(words): words.plain
            case let .point(point): point.plain
            case let .table(table): table.points.map(\.plain).joined(separator: "\n")
            case let .code(lines): lines
            }
        }
    }

    private static func parts(of text: String) -> [Part] {
        // Regex is not Sendable. Compile each pattern once per answer, outside the line and cell loops.
        let divider = /(?:-\s?){3,}|(?:\*\s?){3,}|_{3,}/
        let alignment = /:?-+:?/
        let headingPattern = /#{1,6}\s+(.+?)(?:\s+#+)?/
        let pointPattern = /(?:[-*+•–]|(\d{1,3}[.)]))\s+(.+)/
        let quote = /^(?:>\s*)+/
        var parts: [Part] = [], code: [Substring]?, names: [AttributedString]?, isAfterGap = true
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
            if !isTable { names = nil }
            if words.isEmpty || words.wholeMatch(of: divider) != nil {
                isAfterGap = true
                continue
            }
            if isTable {
                let cells = words.dropFirst().dropLast().split(separator: "|", omittingEmptySubsequences: false).map { $0.trimmingCharacters(in: .whitespaces) }
                if cells.allSatisfy({ $0.wholeMatch(of: alignment) != nil }) { continue }
                let row = cells.map(inline)
                guard let names else {
                    names = row
                    continue
                }
                if !isAfterGap, case let .table(before)? = parts.last { parts[parts.count - 1] = .table(Table(names: names, rows: before.rows + [row])) } else { parts.append(.table(Table(names: names, rows: [row]))) }
            } else if let heading = words.wholeMatch(of: headingPattern) {
                parts.append(.heading(inline(String(heading.1))))
            } else if let point = words.wholeMatch(of: pointPattern) {
                let depth = min(line.prefix(while: \.isWhitespace).reduce(0) { $0 + ($1 == "\t" ? 4 : 1) } / 2, 2)
                parts.append(.point(Point(depth: depth, mark: point.1.map(String.init) ?? "•", text: inline(String(point.2)))))
            } else {
                let words = inline(words.replacing(quote, with: ""))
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
