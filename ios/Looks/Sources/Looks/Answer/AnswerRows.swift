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
                if case let .rows(before)? = blocks.last, before.contains(where: { $0.lead?.kind == .time }), let point = point(of: text) {
                    add([point], to: &blocks)
                } else if let (label, rows) = list(in: text) {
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
        guard Prose.isWhole(sentence), let colon = Prose.colon(in: sentence), sentence.distance(from: sentence.startIndex, to: colon) <= 60, !Prose.isShortened(before: colon, in: sentence) else { return nil }
        let label = String(sentence[..<colon]), rest = Prose.withoutPoint(String(sentence[colon...].dropFirst(2)))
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
        guard !sentence.hasSuffix("?"), !sentence.hasSuffix("!"), Prose.isWhole(sentence) else { return nil }
        let text = Prose.withoutPoint(sentence)
        let parts = Prose.parts(of: text, at: [","])
        // "09.30'da diş hekimi, Merkez Kliniği, 13.00'te öğle yemeği": a new row wherever a time stands first
        // "uçak 2.100 TL, 1 saat, otobüs 450 TL, 8 saat": and otherwise wherever something has a measure of its own
        let isAgenda = parts.first.map(isTimed) == true
        let starts = parts.indices.filter { isAgenda ? isTimed(parts[$0]) : isMeasured(parts[$0]) }
        if starts.first == 0, starts.count > 1 {
            let ends = starts.dropFirst() + [parts.count]
            return all(zip(starts, ends).map { row(of: Array(parts[$0..<$1])) })
        }
        return row(of: parts).map { [$0] }
    }

    /// Whether it is a thing together with its measure: "otobüs 450 TL" or "2 kg domates", not "8 saat".
    private static func isMeasured(_ part: String) -> Bool { Measure.whole(part) == nil && !Measure.isBound(part) && (Measure.leading(part) != nil || Measure.ending(part) != nil) }

    // MARK: what is said after the times of a day

    private static let degrees = Pattern(/\d\s?(?:°|derece)/)
    private static let traffic = Pattern(/[Tt]rafik/)
    private static let alarmSet = Pattern(/(?:(.+ için) )?([Aa]larm\p{L}*) (.+?)(['’]y?[ea])? (kurulu|ayarlı|kuruldu)/)

    /// "Akşam yağmurlu, en yüksek 4°, en düşük -1°", "Eve dönerken trafik yoğun olabilir, 25 dakika sürer" and "Alarmın 07.00'ye kurulu" are
    /// points of the day like the ones above them, and get a line of the same table.
    private static func point(of sentence: String) -> Answer.Row? {
        guard !sentence.hasSuffix("?"), !sentence.hasSuffix("!"), sentence.count <= longestDetail, Prose.isWhole(sentence) else { return nil }
        let text = Prose.withoutPoint(sentence), parts = Prose.parts(of: text, at: [","])
        if let alarm = alarm(in: text) { return alarm }
        if let weather = weather(in: parts) { return weather }
        // whatever has a measure is laid out by it
        guard !isTimed(text), rows(of: sentence) == nil else { return nil }
        if parts.count == 1, degrees.contains(text) { return Answer.Row(sign: .weather, lead: nil, title: text, detail: nil, trail: nil) }
        guard parts.count == 2, parts[0].count <= longestTitle, !parts[0].contains(": ") else { return nil }
        return Answer.Row(sign: traffic.contains(text) ? .way : nil, lead: nil, title: parts[0], detail: parts[1], trail: nil)
    }

    /// "Yarın sabah için alarmın 07.00'ye kurulu"
    private static func alarm(in text: String) -> Answer.Row? {
        guard let match = alarmSet.wholeMatch(text), let time = Measure.whole(String(match.3)), time.kind == .time else { return nil }
        let lead = Measure(kind: .time, before: time.before, number: time.number, after: time.after + (match.4 ?? ""))
        return Answer.Row(sign: nil, lead: lead, title: "\(match.2) \(match.5)", detail: match.1.map(String.init), trail: nil)
    }

    /// The warmest and the coldest of a day in one line.
    private static func weather(in parts: [String]) -> Answer.Row? {
        let ends = parts.suffix(2).compactMap(Measure.ending)
        guard (2...3).contains(parts.count), ends.count == 2, ends.allSatisfy({ $0.measure.kind == .temperature && $0.measure.before.isEmpty }) else { return nil }
        let names = ends.map(\.before).joined(separator: ", "), numbers = ends.map(\.measure.text).joined(separator: " / ")
        let trail = Measure(kind: .temperature, before: "", number: numbers, after: "")
        return parts.count == 3 ? Answer.Row(sign: .weather, lead: nil, title: parts[0], detail: names, trail: trail) : Answer.Row(sign: .weather, lead: nil, title: names, detail: nil, trail: trail)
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
        let isAppointment = isTimed(first), row: Answer.Row
        if let (lead, rest) = Measure.leading(first), !rest.isEmpty || !others.isEmpty {
            let title = rest.isEmpty ? others.removeFirst() : rest
            row = Answer.Row(sign: nil, lead: lead, title: title, detail: line(others), trail: nil)
        } else if let (title, trail) = Measure.ending(first) {
            row = Answer.Row(sign: nil, lead: nil, title: title, detail: line(others), trail: trail)
        } else if let index = others.firstIndex(where: { Measure.whole($0) != nil }), let trail = Measure.whole(others.remove(at: index)) {
            row = Answer.Row(sign: nil, lead: nil, title: first, detail: line(others), trail: trail)
        } else {
            return nil
        }
        // what has a measure of its own is no detail of something else, except of an appointment
        guard isAppointment || !others.contains(where: isMeasured) else { return nil }
        // the number that belongs to this dash is somewhere else
        guard !["-", "–", "+"].contains(row.title.suffix(1)) else { return nil }
        guard row.title.count <= longestTitle, (row.detail?.count ?? 0) <= longestDetail, (row.trail?.text.count ?? 0) <= longestTrail else { return nil }
        return Answer.Row(sign: nil, lead: row.lead, title: withoutSign(row.title), detail: row.detail, trail: row.trail)
    }

    /// "Pazartesi:" of "Pazartesi: 3°", and "Can;" of "Üçüncüsü Can; 1 km"
    private static func withoutSign(_ title: String) -> String { title.count > 1 && ",;:".contains(title.suffix(1)) ? String(title.dropLast()) : title }

    private static let amountOfSomething = Pattern(/(\d+(?:[.,\/]\d+)?|½|[Yy]arım) (\p{Ll}[^,]*)/)

    /// One thing of a list is always a row.
    private static func item(_ text: String, number: Measure?) -> Answer.Row {
        let text = Prose.withoutPoint(text)
        let plain = Answer.Row(sign: nil, lead: number, title: withoutSign(text), detail: nil, trail: nil)
        guard Prose.isWhole(text) else { return plain }
        let named = Prose.separator(in: text).map { text.replacingCharacters(in: $0, with: ", ") } ?? text
        let parts = Prose.parts(of: named, at: [",", ":"])
        guard let number else {
            if let row = row(of: parts) { return row }
            // "1 soğan" is an amount here, in a sentence it could be anything
            if let match = amountOfSomething.wholeMatch(text) {
                return Answer.Row(sign: nil, lead: Measure(kind: .amount, before: "", number: String(match.1), after: ""), title: String(match.2), detail: nil, trail: nil)
            }
            return parts.count == 2 && parts[0].count <= 40 ? Answer.Row(sign: nil, lead: nil, title: withoutSign(parts[0]), detail: parts[1], trail: nil) : plain
        }
        // what is counted has its number on the left, so a measure can only stand on the right
        guard let row = row(of: parts), row.lead == nil else { return plain }
        return Answer.Row(sign: nil, lead: number, title: row.title, detail: row.detail, trail: row.trail)
    }

    private static func line(_ parts: [String]) -> String? { parts.isEmpty ? nil : parts.joined(separator: ", ") }
}
