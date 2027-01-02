import Foundation

/// Steps that follow each other, as they are shown: one that goes on right now, and the ones before it folded into a sentence.
struct ChatRun: Hashable, Sendable {
    let done: [ChatStep]
    let live: ChatStep?

    /// `isLast` is whether nothing has come after these steps and the chat is still under way: a step that never ended is over, too, once its chat is.
    init(_ steps: [ChatStep], isLast: Bool) {
        let goesOn = isLast && steps.last?.state == .running
        live = goesOn ? steps.last : nil
        done = goesOn ? steps.dropLast() : steps
    }

    /// One step alone says itself what it was.
    var isFolded: Bool { done.count > 1 }

    var pictures: [ChatPicture] { done.compactMap(\.picture) }

    /// What was done most often, as a sign.
    var glyph: Glyph {
        let counts = Dictionary(grouping: done, by: \.doing).mapValues(\.count)
        // the first of those that are as many
        return done.map(\.doing).max { (counts[$0] ?? 0) < (counts[$1] ?? 0) }?.glyph ?? Doing.phone.glyph
    }

    /// "2 uygulama açtı, 3 sayfa okudu": what was done, in the order in which it began.
    var sentence: String {
        let worked = done.filter { $0.state != .failed }, failed = done.count - worked.count
        let kinds = worked.map(\.doing).reduce(into: [Doing]()) { if !$0.contains($1) { $0.append($1) } }
        // thinking and waiting say something only where nothing else was done
        let telling = kinds.filter { $0 != .thinking && $0 != .waiting }
        var parts = (telling.isEmpty ? kinds : telling).map { kind in Self.say(kind, Self.count(kind, in: worked)) }
        if failed > 0 { parts.append(localized("\(failed) adım olmadı")) }
        return parts.joined(separator: ", ").begun
    }

    /// Who goes back to an app or a page has not opened a second one.
    private static func count(_ kind: Doing, in steps: [ChatStep]) -> Int {
        let steps = steps.filter { $0.doing == kind }
        return kind == .opening || kind == .reading ? Set(steps.map(\.text)).count : steps.count
    }

    private static func say(_ kind: Doing, _ count: Int) -> String {
        switch kind {
        case .searching: localized("internette \(count) arama yaptı")
        case .opening: localized("\(count) uygulama açtı")
        case .pressing: localized("\(count) kez dokundu")
        case .writing: localized("\(count) kez yazdı")
        case .reading: localized("\(count) sayfa okudu")
        case .planning: localized("\(count) plan yaptı")
        case .phone: localized("telefonda \(count) iş yaptı")
        case .thinking: localized("düşündü")
        case .waiting: localized("bekledi")
        }
    }
}

/// One row of a chat.
enum ChatLine: Identifiable, Equatable {
    case entry(ChatEntry)
    /// What the agent tells. Nil: it is still being written.
    case answer(ChatEntry.ID, String?)
    case steps(ChatEntry.ID, ChatRun)
    case helpers([ChatHelper])

    enum ID: Hashable { case entry(ChatEntry.ID), helpers }

    var id: ID {
        switch self {
        case let .entry(entry): .entry(entry.id)
        case let .answer(id, _), let .steps(id, _): .entry(id)
        case .helpers: .helpers
        }
    }

    /// The rows of a chat. The helpers stand where they were called: below the first thing that was told of this request, and above their notes.
    static func lines(of entries: [ChatEntry], helpers: [ChatHelper], isUnderWay: Bool) -> [ChatLine] {
        var lines: [ChatLine] = entries.enumerated().map { place, entry in
            switch entry.kind {
            case let .steps(steps): .steps(entry.id, ChatRun(steps, isLast: isUnderWay && place == entries.count - 1))
            case let .told(text): .answer(entry.id, text)
            case .said, .failed, .asked, .note: .entry(entry)
            }
        }
        guard !helpers.isEmpty else { return lines }
        let request = entries.lastIndex { if case .said = $0.kind { true } else { false } }.map { $0 + 1 } ?? 0
        let place = entries[request...].firstIndex { entry in
            switch entry.kind {
            case .told, .note: true
            case .said, .steps, .failed, .asked: false
            }
        }
        if let place {
            if case .note = entries[place].kind { lines.insert(.helpers(helpers), at: place) } else { lines.insert(.helpers(helpers), at: place + 1) }
        } else {
            lines.append(.helpers(helpers))
        }
        return lines
    }
}

extension ChatLine {
    /// The first of the newest entries, as many as fill a page in any case. The highest iPhone has 956 points.
    static func newest(of entries: [ChatEntry], scale: CGFloat) -> ChatEntry.ID? {
        var left: CGFloat = 956
        let first = entries.reversed().first { entry in
            left -= entry.leastHeight(scale)
            return left <= 0
        }
        return (first ?? entries.first)?.id
    }
}

extension ChatEntry {
    /// It is at least so high, and mostly a little higher: some fifty letters stand in a row at the usual size, and a line of its own is seldom full.
    fileprivate func leastHeight(_ scale: CGFloat) -> CGFloat {
        let rows = { (text: String) in max(CGFloat(text.utf8.count) * scale / 55 + CGFloat(text.utf8.count { $0 == 10 }) * 0.4, 1) * 22 * scale }
        return switch kind {
        case let .said(text, _): 40 + rows(text)
        case let .told(text), let .failed(text): 12 + rows(text)
        case .steps, .asked, .note: 19 * scale
        }
    }
}

/// Whether the page keeps to the end of the chat.
enum Following {
    /// He lets go by drawing it back with his finger, and takes up again at the very end. What grows by itself changes nothing.
    static func next(_ follows: Bool, isAtEnd: Bool, isDrawnBack: Bool) -> Bool { isAtEnd || follows && !isDrawnBack }
}

/// How much of a chat is below what he sees.
enum Left {
    case little, page, many

    /// The key that leads to the end is there from 320 points on, as in T3 Code.
    init(_ points: CGFloat, page: CGFloat) { self = points > page ? .many : points > 320 ? .page : .little }
}
