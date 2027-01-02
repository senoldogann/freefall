import Foundation
import Looks
import Reflex

/// What the app heard of one request while it was done, for its picture (`Descent`). Seconds are since his last word.
struct Trail: Equatable {
    struct Step: Equatable {
        let at: Double
        let what: String
        let doing: Doing?
    }
    struct Question: Equatable {
        let at: Double
        let question: String
        var reply: Reply?
    }
    struct Reply: Equatable {
        let at: Double
        let isGiven: Bool
    }
    struct End: Equatable {
        let at: Double
        let text: String
        let hasWorked: Bool
    }
    /// A moment as whoever thinks has named it (`mac/src/recount.rs`).
    struct Named: Equatable, Codable {
        let at: Double
        let what: String
        let more: String
    }

    /// The number of the request.
    fileprivate(set) var request: String
    let said: String
    let began: ContinuousClock.Instant
    fileprivate(set) var steps: [Step] = []
    fileprivate(set) var questions: [Question] = []
    fileprivate(set) var thoughts: [ClosedRange<Double>] = []
    fileprivate var thinkingSince: Double?
    fileprivate(set) var end: End?
    /// The entry of the past it belongs to.
    fileprivate(set) var turn: UUID?
    /// Empty until somebody has named the moments.
    fileprivate(set) var names: [Named] = []
    /// Somebody has been asked for them, and nobody is asked twice.
    fileprivate var isAsked = false

    fileprivate func seconds(at time: ContinuousClock.Instant) -> Double { max(0, (time - began) / .seconds(1)) }

    fileprivate mutating func thought(endsAt end: Double) {
        if let since = thinkingSince { thoughts.append(since...max(since, end)) }
        thinkingSince = nil
    }

    // MARK: the picture

    /// The picture has room for so many letters in a line, and for so many moments between his word and the end.
    private static let longestWhat = 26, longestMore = 34, mostNamed = 7

    /// Nil while it has not ended.
    var descent: Descent? {
        guard let end else { return nil }
        let between = names.isEmpty ? Self.named(steps) : names.map { Descent.Moment(at: $0.at, what: $0.what, more: $0.more, kind: .step) }
        let asked = questions.flatMap { question in
            [Descent.Moment(at: question.at, what: localized("Sana soruldu"), more: Self.cut(Self.shareable(question.question), to: Self.longestMore), kind: .asked)]
                + (question.reply.map { [Descent.Moment(at: $0.at, what: $0.isGiven ? localized("Evet dedin") : localized("Hayır dedin"), more: "", kind: $0.isGiven ? .yes : .no)] } ?? [])
        }
        // at the same second a step comes before the question about it
        let middle = (between + asked).enumerated().sorted { ($0.element.at, $0.offset) < ($1.element.at, $1.offset) }.map(\.element)
        let first = Descent.Moment(at: 0, what: localized("Söyledin"), more: "", kind: .said)
        let last = Descent.Moment(
            at: max(end.at, middle.last?.at ?? 0), what: end.hasWorked ? localized("Bitti") : localized("Olmadı"),
            more: Self.cut(Self.shareable(Self.firstSentence(of: end.text)), to: Self.longestMore), kind: end.hasWorked ? .landed : .failed
        )
        return Descent(said: Self.shareable(said), moments: [first] + middle + [last], thoughts: thoughts, steps: steps.count)
    }

    /// The moments by the kinds of the steps, where nobody who thinks has named them: the opening of each app, and between two of them what was done most.
    static func named(_ steps: [Step]) -> [Descent.Moment] {
        var found: [(moment: Descent.Moment, weight: Int)] = []
        var apps: Set<String> = []
        var between: [Step] = []
        func close() {
            let kinds = between.compactMap(\.doing).filter { words(for: $0, count: 1) != nil }
            let counted = Dictionary(grouping: kinds) { $0 }.mapValues(\.count)
            // of two that were done as often, the first
            if let most = kinds.max(by: { counted[$0, default: 0] < counted[$1, default: 0] }), let count = counted[most],
               let step = between.first(where: { $0.doing == most }), let what = words(for: most, count: count) {
                found.append((Descent.Moment(at: step.at, what: what, more: "", kind: .step), count))
            }
            between = []
        }
        for step in steps {
            if step.doing == .opening, let app = opened(step.what), apps.insert(app).inserted {
                close()
                found.append((Descent.Moment(at: step.at, what: cut(localized("\(app) açıldı"), to: longestWhat), more: "", kind: .step), .max))
            } else {
                between.append(step)
            }
        }
        close()
        // the apps stay, and of the rest what was least
        while found.count > mostNamed {
            let least = found.indices.filter { found[$0].weight < .max }.min { (found[$0].weight, -$0) < (found[$1].weight, -$1) }
            found.remove(at: least ?? found.count - 1)
        }
        return found.map(\.moment)
    }

    /// The app in "Safari açılıyor" or "Opening Safari", as `mac/src/core/narrate.rs` says it. Nil for going back and the like.
    private static func opened(_ text: String) -> String? {
        if text.hasSuffix(" açılıyor") { return String(text.dropLast(" açılıyor".count)) }
        return text.hasPrefix("Opening ") ? String(text.dropFirst("Opening ".count)) : nil
    }

    /// Nil for what is no deed to tell of, such as waiting or going back.
    private static func words(for doing: Doing, count: Int) -> String? {
        switch doing {
        case .writing: count == 1 ? localized("Bir alan yazıldı") : localized("\(count) alan yazıldı")
        case .pressing: count == 1 ? localized("Bir seçim yapıldı") : localized("\(count) seçim yapıldı")
        case .reading: count == 1 ? localized("Bir sayfa okundu") : localized("\(count) sayfa okundu")
        case .searching: localized("İnternete bakıldı")
        case .planning: localized("Plan yapıldı")
        case .phone: localized("Telefonda halledildi")
        case .thinking, .opening, .waiting: nil
        }
    }

    static func firstSentence(of text: String) -> String {
        let plain = Markdown.plain(text)
        var first = plain
        plain.enumerateSubstrings(in: plain.startIndex..., options: .bySentences) { sentence, _, _, stop in
            first = sentence ?? plain
            stop = true
        }
        let trimmed = first.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.hasSuffix(".") ? String(trimmed.dropLast()) : trimmed
    }

    /// Others may see the picture: digits of a card, an account, an order or a telephone are not in it, also not the last four. They may have spaces or hyphens
    /// between them. A year may stay. `tells_a_number` in `mac/src/recount.rs` does the same with what whoever thinks has written.
    static func shareable(_ text: String) -> String {
        text.replacing(/…?\d(?:[ -]*\d){3,}/) { run in (1900..<2100).contains(Int(run.output) ?? 0) ? String(run.output) : "…" }
    }

    /// At most so many letters, cut at a word.
    static func cut(_ text: String, to most: Int) -> String {
        guard text.count > most else { return text }
        let room = text.prefix(most)
        let whole = room.lastIndex(of: " ").map { room[..<$0] } ?? room.dropLast()
        return whole.trimmingCharacters(in: CharacterSet(charactersIn: " ,;:.")) + "…"
    }
}

/// The last requests as they were heard, in memory only: names from pages stand in them, and such things are never written to the disk (`Turn.answer`).
struct Trails: Equatable {
    static let most = 20
    private(set) var all: [Trail] = []

    /// A request that goes on is heard further.
    mutating func begin(_ request: String, said: String, at time: ContinuousClock.Instant) {
        guard !all.contains(where: { $0.request == request }) else { return }
        all = Array((all + [Trail(request: request, said: said, began: time)]).suffix(Self.most))
    }

    /// What he has said goes on with something that has a number of its own.
    mutating func become(_ request: String, _ other: String) { if let at = all.firstIndex(where: { $0.request == request }) { all[at].request = other } }

    /// One that has ended hears nothing more.
    private mutating func change(_ request: String, _ change: (inout Trail) -> Void) {
        guard let at = all.firstIndex(where: { $0.request == request && $0.end == nil }) else { return }
        change(&all[at])
    }

    /// A step, or that somebody begins to think.
    mutating func working(_ request: String, _ text: String, _ doing: Doing?, at time: ContinuousClock.Instant) {
        change(request) { trail in
            let at = trail.seconds(at: time)
            trail.thought(endsAt: at)
            if doing == .thinking { trail.thinkingSince = at } else { trail.steps.append(.init(at: at, what: text, doing: doing)) }
        }
    }

    mutating func asked(_ request: String, _ question: String, at time: ContinuousClock.Instant) {
        change(request) { trail in
            let at = trail.seconds(at: time)
            trail.thought(endsAt: at)
            trail.questions.append(.init(at: at, question: question))
        }
    }

    /// His reply to the last question.
    mutating func replied(_ request: String, isGiven: Bool, at time: ContinuousClock.Instant) {
        change(request) { trail in
            guard let last = trail.questions.indices.last, trail.questions[last].reply == nil else { return }
            trail.questions[last].reply = .init(at: trail.seconds(at: time), isGiven: isGiven)
        }
    }

    /// Nobody hears any more who thinks, until the line is back.
    mutating func lostLine(at time: ContinuousClock.Instant) {
        for trail in all { change(trail.request) { $0.thought(endsAt: $0.seconds(at: time)) } }
    }

    mutating func end(_ request: String, turn: UUID, _ text: String, hasWorked: Bool, at time: ContinuousClock.Instant) {
        change(request) { trail in
            let at = trail.seconds(at: time)
            trail.thought(endsAt: at)
            trail.end = .init(at: at, text: text, hasWorked: hasWorked)
            trail.turn = turn
        }
    }

    /// No entry of the past comes of it, or it turned out to be a job of several parts.
    mutating func drop(_ request: String) { all.removeAll { $0.request == request } }

    func of(turn: UUID) -> Trail? { all.first { $0.turn == turn } }

    /// What has gone from the past goes from here.
    mutating func keep(turns: [UUID]) {
        all.removeAll { trail in trail.turn.map { !turns.contains($0) } ?? false }
    }

    /// Also one that has no entry yet, and what stands in its steps and questions.
    mutating func forget(_ forgotten: Forgotten) {
        all.removeAll { trail in
            forgotten.concerns(([trail.said, trail.end?.text ?? ""] + trail.steps.map(\.what) + trail.questions.map(\.question) + trail.names.flatMap { [$0.what, $0.more] }).joined(separator: " "))
        }
    }

    /// The one of this entry, if nobody has been asked about it yet. From now on somebody has.
    mutating func ask(turn: UUID) -> Trail? {
        guard let at = all.firstIndex(where: { $0.turn == turn && !$0.isAsked && !$0.steps.isEmpty }) else { return nil }
        all[at].isAsked = true
        return all[at]
    }

    mutating func named(_ request: String, _ names: [Trail.Named]) {
        guard let at = all.firstIndex(where: { $0.request == request }) else { return }
        all[at].names = names
    }
}

extension Trail {
    /// What whoever thinks gets of it.
    struct Recount: Equatable, Encodable {
        struct Step: Equatable, Encodable {
            let at: Double
            let what: String
        }

        let id: String
        let said: String
        let told: String
        let steps: [Step]
    }

    var recount: Recount {
        Recount(id: request, said: said, told: end?.text ?? "", steps: steps.map { .init(at: ($0.at * 10).rounded() / 10, what: $0.what) })
    }
}
