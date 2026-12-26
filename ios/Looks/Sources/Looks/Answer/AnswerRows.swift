import Foundation

/// Finds the rows in the sentences of an answer. What is not clearly one stays prose.
enum AnswerRows {
    static func blocks(of pieces: [Prose.Piece]) -> [Answer.Block] {
        var blocks: [Answer.Block] = []
        for piece in pieces {
            switch piece {
            case let .item(text, number):
                add([item(text, number: number)], to: &blocks)
            case let .sentence(text, isNewLine):
                if let (label, rows) = list(in: text) {
                    blocks += [.heading(label), .rows(rows)]
                } else if text.hasSuffix(":"), text.count <= 60 {
                    blocks.append(.heading(String(text.dropLast())))
                } else if let rows = rows(of: text) {
                    add(rows, to: &blocks)
                } else if !isNewLine, case let .prose(before)? = blocks.last, before.count + text.count < 180 {
                    blocks[blocks.count - 1] = .prose("\(before) \(text)")
                } else {
                    blocks.append(.prose(text))
                }
            }
        }
        return blocks
    }

    private static func add(_ rows: [Answer.Row], to blocks: inout [Answer.Block]) {
        if case let .rows(before)? = blocks.last {
            blocks[blocks.count - 1] = .rows(before + rows)
        } else {
            blocks.append(.rows(rows))
        }
    }

    /// "Malzemeler: 1 soğan, 2 havuç" is a name and a list. Not "Not: metro bugün çalışmıyor, geç kalabilirsin".
    static func list(in sentence: String) -> (label: String, rows: [Answer.Row])? {
        guard let colon = sentence.firstRange(of: ": "), sentence.distance(from: sentence.startIndex, to: colon.lowerBound) <= 60, !Prose.isShortened(before: colon.lowerBound, in: sentence) else { return nil }
        let label = String(sentence[..<colon.lowerBound]), rest = Prose.withoutPoint(String(sentence[colon.upperBound...]))
        let isSplitBySemicolon = rest.contains("; ")
        let parts = Prose.parts(of: rest, at: isSplitBySemicolon ? [";"] : [","])
        // between commas, what only says how far or until when belongs to the thing before it
        let things = isSplitBySemicolon ? parts : parts.reduce(into: [String]()) { things, part in
            if !things.isEmpty, Measure.whole(part) != nil || part.hasSuffix(" kadar") { things[things.count - 1] += ", \(part)" } else { things.append(part) }
        }
        let rows = things.map { item($0, number: nil) }
        let measured = rows.count { $0.lead != nil || $0.trail != nil }
        let areWords = things.allSatisfy { $0.split(separator: " ").count <= 4 }
        guard things.count >= 2, measured * 2 >= things.count || (things.count >= 3 && areWords), rows.allSatisfy({ $0.title.count <= longestTitle }) else { return nil }
        return (label, rows)
    }

    static func rows(of sentence: String) -> [Answer.Row]? {
        guard !sentence.hasSuffix("?"), !sentence.hasSuffix("!") else { return nil }
        let text = Prose.withoutPoint(sentence)
        let parts = Prose.parts(of: text, at: [","])
        // "09.30'da diş hekimi, Merkez Kliniği, 13.00'te öğle yemeği": a new row wherever a time stands first
        let starts = parts.indices.filter { isTimed(parts[$0]) }
        if starts.first == 0, starts.count > 1 {
            let ends = starts.dropFirst() + [parts.count]
            return all(zip(starts, ends).map { row(of: Array(parts[$0..<$1])) })
        }
        // "En yüksek 2°, en düşük -1°"
        if parts.count > 1, parts.allSatisfy({ Measure.whole($0) == nil && Measure.ending($0) != nil }) { return all(parts.map { row(of: [$0]) }) }
        return row(of: parts).map { [$0] }
    }

    static func isTimed(_ text: String) -> Bool {
        guard let kind = Measure.leading(text)?.measure.kind else { return false }
        return kind == .time || kind == .day
    }

    private static func all(_ rows: [Answer.Row?]) -> [Answer.Row]? {
        let found = rows.compactMap(\.self)
        return found.count == rows.count ? found : nil
    }

    private static let longestTitle = 64, longestDetail = 100, longestTrail = 18

    /// A row has a measure, or it is none.
    private static func row(of parts: [String]) -> Answer.Row? {
        guard let first = parts.first else { return nil }
        var others = Array(parts.dropFirst())
        let row: Answer.Row
        if let (lead, rest) = Measure.leading(first), !rest.isEmpty || !others.isEmpty {
            let title = rest.isEmpty ? others.removeFirst() : rest
            row = Answer.Row(lead: lead, title: title, detail: line(others), trail: nil)
        } else if let (title, trail) = Measure.ending(first) {
            row = Answer.Row(lead: nil, title: title, detail: line(others), trail: trail)
        } else if let index = others.firstIndex(where: { Measure.whole($0) != nil }), let trail = Measure.whole(others.remove(at: index)) {
            row = Answer.Row(lead: nil, title: first, detail: line(others), trail: trail)
        } else {
            return nil
        }
        guard row.title.count <= longestTitle, (row.detail?.count ?? 0) <= longestDetail, (row.trail?.text.count ?? 0) <= longestTrail else { return nil }
        // "Pazartesi: 3°"
        return row.title.hasSuffix(":") ? Answer.Row(lead: row.lead, title: String(row.title.dropLast()), detail: row.detail, trail: row.trail) : row
    }

    /// One thing of a list is always a row.
    private static func item(_ text: String, number: Measure?) -> Answer.Row {
        let text = Prose.withoutPoint(text)
        let named = text.replacing(/\s[-–]\s/, with: ", ", maxReplacements: 1)
        let parts = Prose.parts(of: named, at: [",", ":"])
        let plain = Answer.Row(lead: number, title: text, detail: nil, trail: nil)
        guard let number else {
            if let row = row(of: parts) { return row }
            // "1 soğan" is an amount here, in a sentence it could be anything
            if let match = text.wholeMatch(of: /(\d+(?:[.,\/]\d+)?|½|[Yy]arım) (\p{Ll}[^,]*)/) {
                return Answer.Row(lead: Measure(kind: .amount, before: "", number: String(match.1), after: ""), title: String(match.2), detail: nil, trail: nil)
            }
            return parts.count == 2 && parts[0].count <= 40 ? Answer.Row(lead: nil, title: parts[0], detail: parts[1], trail: nil) : plain
        }
        // what is counted has its number on the left, so a measure can only stand on the right
        guard let row = row(of: parts), row.lead == nil else { return plain }
        return Answer.Row(lead: number, title: row.title, detail: row.detail, trail: row.trail)
    }

    private static func line(_ parts: [String]) -> String? { parts.isEmpty ? nil : parts.joined(separator: ", ") }
}
