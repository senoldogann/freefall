import Foundation
import ImageIO
import Looks
import Observation
import Reflex

/// What is known of a chat without opening its file.
struct ChatSummary: Identifiable, Codable, Equatable, Sendable {
    let id: UUID
    var title: String
    /// He has given it this name, and nobody else changes it.
    var isNamed: Bool
    var group: ChatGroup.ID?
    /// How its last answer begins.
    var line: String
    var at: Date
    /// How the last request in it ended. Nil while one is under way.
    var hasWorked: Bool?
    /// The number of that request. A job that waits for him is found again by it after iOS has ended the app.
    var request: String
}

/// All that stands in one chat, for as long as it is on the screen or something is done for it.
@MainActor
@Observable
final class ChatBook {
    let id: ChatSummary.ID
    fileprivate(set) var entries: [ChatEntry]
    /// The parts of a longer job, and whoever finds something out for it.
    var helpers: [ChatHelper] { parts + finders }
    fileprivate var parts: [ChatHelper] = []
    fileprivate var finders: [ChatHelper] = []
    /// What the owner has to decide right now.
    fileprivate(set) var question: Inquiry? { didSet { needsKey = false } }
    /// He has agreed in words, and that takes the key.
    fileprivate(set) var needsKey = false
    let live = LiveText()

    fileprivate init(id: ChatSummary.ID, entries: [ChatEntry]) { (self.id, self.entries) = (id, entries) }
}

/// Every conversation with what was said, done and told in it. The assistant says what happens to a request, by its number; whose chat that is stands here.
@MainActor
@Observable
final class Chats {
    /// So many are kept, and of so many of the newest the pictures, too.
    static let most = 200, mostWithPictures = 30

    private struct Index: Codable, Sendable {
        var chats: [ChatSummary]
        var groups: [ChatGroup]
    }

    private struct UnderWay {
        let chat: ChatSummary.ID
        let began: Date
        /// The entry with his words.
        let said: ChatEntry.ID
        /// What he has said since, as long as nobody tells that it was heard.
        var unheard: [ChatEntry] = []
    }

    /// The newest first.
    private(set) var all: [ChatSummary] = []
    private(set) var groups: [ChatGroup] = []
    /// What the chats are at for which something is done.
    private(set) var standing: [ChatSummary.ID: ChatStanding] = [:]
    @ObservationIgnored private var books: [ChatSummary.ID: ChatBook] = [:]
    /// What he has written and not sent.
    @ObservationIgnored var unsent: [ChatSummary.ID: String] = [:]
    /// The chat that he looks at. Its book stays open.
    @ObservationIgnored private(set) var shown: ChatSummary.ID?
    @ObservationIgnored private var requests: [String: UnderWay] = [:]
    /// What is asked and what is being done in each that is under way, for the list.
    private var questions: [ChatSummary.ID: String] = [:]
    private var atHand: [ChatSummary.ID: String] = [:]

    /// What was under way in chats that he has deleted. Nothing of it is written down any more.
    @ObservationIgnored private var unwanted: Set<String> = []
    /// Those that came to an end since the app began, and the entry with what came of them.
    @ObservationIgnored private var over: [(request: String, chat: ChatSummary.ID, end: ChatEntry.ID)] = []

    /// For the log. Nothing of a chat is in it.
    @ObservationIgnored var onNote: (String) -> Void = { _ in }
    @ObservationIgnored private var shelf: ChatShelf?
    /// What was forgotten while the files could not be read.
    @ObservationIgnored private var unheard: [Forgotten] = []
    @ObservationIgnored private var changed: Set<ChatSummary.ID?> = []
    @ObservationIgnored private var erased: Set<ChatSummary.ID> = []
    @ObservationIgnored private var writing: Task<Void, Never>?
    @ObservationIgnored private var lastWrite: Task<Bool, Never>?

    /// Whether what is on the disk was read.
    var isOpen: Bool { shelf != nil }

    /// What is on the disk joins what was said since the app began. A phone that nobody has unlocked since it started gives nothing to read, and then this is called
    /// again. `past`: the list from before there were chats.
    func open(_ shelf: ChatShelf, past: [Turn]) throws {
        guard self.shelf == nil else { return }
        let index: Index
        if let kept = try shelf.read("index", as: Index.self) {
            index = kept
            // iOS ended the app while this was being deleted, or before the list knew of it
            let known = Set(kept.chats.map(\.id.uuidString))
            for name in shelf.names where name != "index" && !known.contains(String(name.prefix { $0 != "." })) { try shelf.erase(name) }
        } else {
            index = Index(chats: try past.map { try Self.keep($0, on: shelf) }, groups: [])
            // the old list is thrown away after this
            try shelf.write(index, as: "index")
        }
        self.shelf = shelf
        let known = Set(all.map(\.id))
        // one that was under way when the app ended never heard how it went
        all = (all + index.chats.filter { !known.contains($0.id) }.map { chat in
            var chat = chat
            chat.hasWorked = chat.hasWorked ?? false
            return chat
        }).sorted { $0.at > $1.at }
        groups = index.groups + groups.filter { group in !index.groups.contains { $0.id == group.id } }
        for forgotten in unheard { forget(forgotten) }
        unheard = []
        // what was said before belongs on the disk as well
        for id in [nil] + known.map(Optional.some) { change(id) }
    }

    /// A request of the old list becomes a chat that is over.
    private static func keep(_ turn: Turn, on shelf: ChatShelf) throws -> ChatSummary {
        let entries = [ChatEntry(at: turn.date, kind: .said(turn.request, [])), ChatEntry(at: turn.date, kind: turn.hasWorked ? .told(turn.result) : .failed(turn.result))]
        try shelf.write(entries, as: turn.id.uuidString)
        return ChatSummary(id: turn.id, title: title(of: turn.request), isNamed: false, group: nil, line: Markdown.opening(turn.result), at: turn.date, hasWorked: turn.hasWorked, request: turn.id.uuidString)
    }

    /// The list, as it is shown.
    var rows: [ChatRow] { all.map(row) }

    /// Nil for a chat in which nothing was asked yet.
    func row(of id: ChatSummary.ID) -> ChatRow? { all.first { $0.id == id }.map(row) }

    private func row(of chat: ChatSummary) -> ChatRow {
        let standing = standing[chat.id]
        let line = switch standing {
        case .asking: questions[chat.id] ?? chat.line
        case nil: chat.line
        default: atHand[chat.id] ?? ""
        }
        return ChatRow(id: chat.id, title: chat.title, standing: standing ?? (chat.hasWorked == false ? .failed : .done), line: line, group: chat.group, at: chat.at)
    }

    /// Whether any of them waits for him.
    var isAsking: Bool { standing.values.contains { if case .asking = $0 { true } else { false } } }

    // MARK: what he looks at

    /// Opens the book of a chat, also of one that has just been begun and has nothing in it.
    func book(of id: ChatSummary.ID) -> ChatBook {
        if let book = books[id] { return book }
        let book = ChatBook(id: id, entries: kept(id))
        books[id] = book
        return book
    }

    /// Nil: he looks at no chat.
    func look(at id: ChatSummary.ID?) {
        let before = shown
        shown = id
        if let before, before != id { close(before) }
    }

    /// Lets go of a book that nobody needs, once it is written.
    private func close(_ id: ChatSummary.ID) {
        guard shown != id, standing[id] == nil, !changed.contains(id) else { return }
        books[id] = nil
    }

    private func kept(_ id: ChatSummary.ID) -> [ChatEntry] {
        guard let shelf, all.contains(where: { $0.id == id }) else { return [] }
        do {
            var entries = try shelf.read(id.uuidString, as: [ChatEntry].self) ?? []
            Self.settle(&entries)
            return entries
        } catch {
            onNote("a chat cannot be read: \(type(of: error))")
            try? shelf.setAside(id.uuidString)
            return []
        }
    }

    /// The bytes of a picture, read beside the main thread.
    func picture(_ picture: ChatPicture, of id: ChatSummary.ID) async -> Data? {
        guard let shelf else { return nil }
        return await Task.detached { try? shelf.bytes(of: Self.name(of: picture.id, in: id)) }.value
    }

    nonisolated private static func name(of picture: ChatPicture.ID, in chat: ChatSummary.ID) -> String { "\(chat.uuidString).\(picture.uuidString)" }

    // MARK: what happens to a request

    /// What is under way in a chat, if anything is.
    func request(in chat: ChatSummary.ID) -> String? { requests.first { $0.value.chat == chat }?.key }

    /// The chat in which this is under way, or was what came to its end last.
    func chat(of request: String) -> ChatSummary.ID? { requests[request]?.chat ?? all.first { $0.request == request }?.id }

    /// All of it that was asked since the app began, the last at the end.
    func requests(of chat: ChatSummary.ID) -> [String] { over.filter { $0.chat == chat }.map(\.request) + requests.filter { $0.value.chat == chat }.keys }

    func isUnderWay(_ request: String) -> Bool { requests[request] != nil }

    /// The words that it began with.
    func words(of request: String) -> String? {
        guard let under = requests[request], case let .said(words, _)? = book(of: under.chat).entries.first(where: { $0.id == under.said })?.kind else { return nil }
        return words
    }

    /// What was said and told in a chat so far, the last at the end, for whoever thinks: nothing of another chat is in it.
    func before(in id: ChatSummary.ID) -> [Here.Before] {
        var told: [Here.Before] = []
        var said = ""
        for entry in book(of: id).entries {
            switch entry.kind {
            // he may say more while it is under way
            case let .said(words, _), let .asked(_, .words(words)): said += said.isEmpty ? words : "\n" + words
            case let .told(text), let .failed(text):
                if !said.isEmpty { told.append(Here.Before(words: said, answer: String(Markdown.plain(text).prefix(Self.longestAnswer)))) }
                said = ""
            case .steps, .asked, .note: break
            }
        }
        return told.suffix(Self.mostBefore)
    }

    /// As many as the Mac keeps of a talk (`mac/src/serve/talk.rs`). An answer may be a whole summary, and its beginning says what it is about.
    private static let mostBefore = 6, longestAnswer = 1_200

    /// He has asked for something in this chat, which may be a new one.
    func begin(_ request: String, said words: String, pictures: [Data], in id: ChatSummary.ID, at now: Date) {
        // told once more after a line broke
        guard requests[request] == nil else { return }
        let book = book(of: id)
        let shown = pictures.compactMap { keep($0, name: "", of: id) }
        let entry = ChatEntry(at: now, kind: .said(words, shown))
        book.entries.append(entry)
        // those of the last request are over
        (book.parts, book.finders) = ([], [])
        requests[request] = UnderWay(chat: id, began: now, said: entry.id)
        standing[id] = .working(.thinking, since: now)
        if let at = all.firstIndex(where: { $0.id == id }) {
            (all[at].at, all[at].hasWorked, all[at].request) = (now, nil, request)
            all.insert(all.remove(at: at), at: 0)
        } else {
            all.insert(ChatSummary(id: id, title: Self.title(of: words), isNamed: false, group: nil, line: "", at: now, hasWorked: nil, request: request), at: 0)
            dropOldest()
        }
        change(id)
    }

    /// Somebody does it under a number of his own: the phone could not do it by itself, or he goes on with something.
    func become(_ request: String, _ other: String) {
        guard let under = requests.removeValue(forKey: request) else { return }
        // he goes on with it here, and no longer there
        ended(other, localized("Başka bir sohbette sürüyor."), hasWorked: false)
        requests[other] = under
        if let at = all.firstIndex(where: { $0.id == under.chat }) { all[at].request = other }
    }

    /// A job goes on of which this app knows nothing any more, or that nobody here has asked for.
    func takeUp(_ request: String, said words: String) {
        guard requests[request] == nil, !unwanted.contains(request) else { return }
        // he may have said something else there since, such as "devam et"
        let known = all.first { $0.request == request }?.id ?? over.last { $0.request == request }?.chat ?? all.first { $0.title == Self.title(of: words) }?.id
        guard let id = known, self.request(in: id) == nil, let at = all.firstIndex(where: { $0.id == id }),
              let said = book(of: id).entries.last(where: { if case .said = $0.kind { true } else { false } }) else { return begin(request, said: words, pictures: [], in: UUID(), at: .now) }
        requests[request] = UnderWay(chat: id, began: .now, said: said.id)
        standing[id] = .working(.thinking, since: .now)
        (all[at].hasWorked, all[at].request) = (nil, request)
    }

    /// Another one has the screen or is done first.
    func wait(_ request: String) { stand(request) { .waitingForPhone(since: $0) } }

    /// A step, or that somebody thinks.
    func working(_ request: String, _ text: String, _ doing: Doing?) {
        let doing = doing ?? .thinking
        // between two steps on the screen he thinks, and it stays his
        let keepsScreen = if doing == .thinking, let chat = requests[request]?.chat, case .usingPhone? = standing[chat] { true } else { false }
        stand(request) { doing.needsScreen || keepsScreen ? .usingPhone(since: $0) : .working(doing, since: $0) }
        guard doing != .thinking else { return }
        if let chat = requests[request]?.chat { atHand[chat] = text }
        steps(of: request) { steps in
            Self.end(&steps)
            steps.append(ChatStep(text: text, doing: doing, state: .running))
        }
    }

    /// The last step did not fit.
    func missed(_ request: String) { steps(of: request) { steps in if let last = steps.indices.last { steps[last].state = .failed } } }

    /// What the agent has just looked at.
    func looked(_ request: String, at jpeg: Data, name: String) {
        guard let chat = requests[request]?.chat, let picture = keep(jpeg, name: name, of: chat) else { return }
        steps(of: request) { steps in
            if steps.isEmpty { steps.append(ChatStep(text: name, doing: .reading, state: .running)) }
            steps[steps.count - 1].picture = picture
        }
    }

    /// All of the answer so far.
    func writing(_ request: String, _ text: String) {
        guard let chat = requests[request]?.chat else { return }
        book(of: chat).live.write(text)
    }

    func asked(_ request: String, _ inquiry: Inquiry) {
        guard let chat = requests[request]?.chat, case let book = book(of: chat), book.question != inquiry else { return }
        book.live.clear()
        book.question = inquiry
        questions[chat] = inquiry.question
        endSteps(of: request)
        standing[chat] = .asking(since: .now)
        change(chat)
    }

    /// What he has said agrees to what is asked.
    func needsKey(_ request: String) { if let chat = requests[request]?.chat { book(of: chat).needsKey = true } }

    /// He has answered, or nobody waits for his answer any more.
    func replied(_ request: String, _ reply: ChatReply) {
        guard let under = requests[request], case let book = book(of: under.chat), let question = book.question else { return }
        book.question = nil
        questions[under.chat] = nil
        book.entries.append(ChatEntry(at: .now, kind: .asked(question, reply)))
        standing[under.chat] = .working(.thinking, since: under.began)
        change(under.chat)
    }

    /// What he has written into a request that is under way.
    func said(_ request: String, _ words: String) {
        guard let chat = requests[request]?.chat else { return }
        let entry = ChatEntry(at: .now, kind: .said(words, []))
        book(of: chat).entries.append(entry)
        requests[request]?.unheard.append(entry)
        change(chat)
    }

    /// Whoever is at it knows now the next so many things that he has said.
    func heard(_ request: String, _ count: Int) { if let unheard = requests[request]?.unheard { requests[request]?.unheard = Array(unheard.dropFirst(count)) } }

    /// Takes back what he said too late for this request, so that it can be asked for anew. Nil if all of it was heard.
    func takeBack(_ request: String) -> String? {
        guard let under = requests[request], !under.unheard.isEmpty else { return nil }
        let late = Set(under.unheard.map(\.id))
        book(of: under.chat).entries.removeAll { late.contains($0.id) }
        requests[request]?.unheard = []
        return under.unheard.compactMap { if case let .said(words, _) = $0.kind { words } else { nil } }.joined(separator: "\n")
    }

    /// Who looks something up for this request, and what each of them is at.
    func helpers(_ request: String, _ helpers: [FromMac.Helper]) {
        guard let chat = requests[request]?.chat else { return }
        let book = book(of: chat), before = book.finders
        book.finders = helpers.enumerated().map { at, helper in
            let old = before.indices.contains(at) ? before[at] : nil
            let state: ChatHelper.State = switch (helper.state, old?.state) {
            case (.waiting, _): .waiting
            // the clock on the page runs by itself, and is not put right with every word about it
            case let (.running, .running(since)): .running(since: since)
            case (.running, _): .running(since: .now.addingTimeInterval(-Double(helper.seconds)))
            case (.done, _): .done(seconds: helper.seconds)
            case (.failed, _): .failed
            }
            return ChatHelper(id: old?.id ?? UUID(), name: helper.name, line: helper.line, state: state)
        }
    }

    /// What one of them lets another one know, or all.
    func note(_ request: String, from: String, to: String, _ text: String) {
        guard let chat = requests[request]?.chat else { return }
        book(of: chat).entries.append(ChatEntry(at: .now, kind: .note(from: from, to: to == "*" ? localized("herkese") : to, text: text)))
        change(chat)
    }

    /// How far the parts of a longer job are.
    func parts(_ request: String, _ steps: [JobStep]) {
        guard let chat = requests[request]?.chat, steps.count > 1 else { return }
        let book = book(of: chat), before = book.parts
        book.parts = steps.enumerated().map { at, step in
            let old = before.indices.contains(at) ? before[at] : nil
            let state: ChatHelper.State = switch (step.state, old?.state) {
            case (.waiting, _), (.parked, _): .waiting
            case let (.running, .running(since)): .running(since: since)
            case (.running, _): .running(since: .now)
            case let (.done, .running(since)): .done(seconds: Int(Date.now.timeIntervalSince(since)))
            case let (.done, .done(seconds)): .done(seconds: seconds)
            case (.done, _): .done(seconds: 0)
            case (.failed, _), (.unsure, _), (.skipped, _): .failed
            }
            return ChatHelper(id: old?.id ?? UUID(), name: step.title, line: "", state: state)
        }
    }

    /// It is over, and this is what came of it.
    func ended(_ request: String, _ text: String, hasWorked: Bool) {
        guard let under = requests.removeValue(forKey: request) else { return }
        // what was seen while it was written stays where it is
        let id = under.chat, book = book(of: id), end = ChatEntry(id: book.live.entry, at: .now, kind: hasWorked ? .told(text) : .failed(text))
        over.append((request, id, end.id))
        // a question to which nobody can answer any more stays as what it was
        if let question = book.question { book.entries.append(ChatEntry(at: .now, kind: .asked(question, .none))) }
        (book.question, standing[id], questions[id], atHand[id]) = (nil, nil, nil, nil)
        Self.settle(&book.entries)
        book.entries.append(end)
        book.live.clear()
        if let at = all.firstIndex(where: { $0.id == id }) { (all[at].line, all[at].hasWorked, all[at].at) = (Markdown.opening(text), hasWorked, .now) }
        change(id)
    }

    /// What came of it after all stands where its chat has said that nobody knows.
    func toldLate(_ request: String, _ text: String, hasWorked: Bool) {
        guard let (_, id, end) = over.last(where: { $0.request == request }), case let book = book(of: id), let entry = book.entries.firstIndex(where: { $0.id == end }) else { return }
        book.entries[entry].kind = hasWorked ? .told(text) : .failed(text)
        // he may have asked for something else there since
        if let at = all.firstIndex(where: { $0.id == id && $0.request == request }) { (all[at].line, all[at].hasWorked, all[at].at) = (Markdown.opening(text), hasWorked, .now) }
        change(id)
    }

    /// It was not meant for us, so nothing of it is kept.
    func dropped(_ request: String) {
        guard let under = requests.removeValue(forKey: request) else { return }
        let book = book(of: under.chat)
        if let from = book.entries.firstIndex(where: { $0.id == under.said }) { book.entries.removeSubrange(from...) }
        book.live.clear()
        (book.question, standing[under.chat], questions[under.chat], atHand[under.chat]) = (nil, nil, nil, nil)
        if book.entries.isEmpty { return remove(under.chat) }
        if let at = all.firstIndex(where: { $0.id == under.chat }) { all[at].hasWorked = true }
        change(under.chat)
    }

    private func stand(_ request: String, _ make: (Date) -> ChatStanding) {
        guard let under = requests[request] else { return }
        let next = make(under.began)
        if standing[under.chat] != next { standing[under.chat] = next }
    }

    /// Steps stay together until something else is told.
    private func steps(of request: String, _ change: (inout [ChatStep]) -> Void) {
        guard let chat = requests[request]?.chat else { return }
        let book = book(of: chat)
        if case var .steps(steps)? = book.entries.last?.kind {
            change(&steps)
            book.entries[book.entries.count - 1].kind = .steps(steps)
        } else {
            var steps: [ChatStep] = []
            change(&steps)
            if !steps.isEmpty { book.entries.append(ChatEntry(at: .now, kind: .steps(steps))) }
        }
        self.change(chat)
    }

    private func endSteps(of request: String) {
        guard let chat = requests[request]?.chat else { return }
        Self.settle(&book(of: chat).entries)
    }

    private static func end(_ steps: inout [ChatStep]) {
        for at in steps.indices where steps[at].state == .running { steps[at].state = .done }
    }

    /// Nothing is under way any more in these.
    private static func settle(_ entries: inout [ChatEntry]) {
        for at in entries.indices {
            guard case var .steps(steps) = entries[at].kind, steps.contains(where: { $0.state == .running }) else { continue }
            end(&steps)
            entries[at].kind = .steps(steps)
        }
    }

    private func keep(_ jpeg: Data, name: String, of chat: ChatSummary.ID) -> ChatPicture? {
        guard let source = CGImageSourceCreateWithData(jpeg as CFData, nil), let facts = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              let width = facts[kCGImagePropertyPixelWidth] as? Int, let height = facts[kCGImagePropertyPixelHeight] as? Int, let shelf else { return nil }
        let picture = ChatPicture(name: name, width: width, height: height)
        do { try shelf.write(bytes: jpeg, as: Self.name(of: picture.id, in: chat)) } catch {
            onNote("a picture is not kept: \(type(of: error))")
            return nil
        }
        return picture
    }

    // MARK: what he does with them

    /// His first words, as far as they fit into one line.
    static func title(of words: String) -> String {
        let plain = words.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        return Trail.cut(plain, to: 44).capitalizedFirst
    }

    func rename(_ id: ChatSummary.ID, _ title: String) {
        let title = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty, let at = all.firstIndex(where: { $0.id == id }) else { return }
        (all[at].title, all[at].isNamed) = (title, true)
        change(nil)
    }

    func move(_ id: ChatSummary.ID, to group: ChatGroup.ID?) {
        guard let at = all.firstIndex(where: { $0.id == id }) else { return }
        all[at].group = group
        change(nil)
    }

    /// New, or changed.
    func put(_ group: ChatGroup) {
        if let at = groups.firstIndex(where: { $0.id == group.id }) { groups[at] = group } else { groups.append(group) }
        change(nil)
    }

    /// Folded, or open again.
    func fold(_ group: ChatGroup.ID) {
        guard let at = groups.firstIndex(where: { $0.id == group }) else { return }
        groups[at].isOpen.toggle()
        change(nil)
    }

    /// Its chats stay.
    func takeApart(_ group: ChatGroup.ID) {
        groups.removeAll { $0.id == group }
        for at in all.indices where all[at].group == group { all[at].group = nil }
        change(nil)
    }

    /// Gone from the disk as well. What is under way in it has to be stopped first.
    func remove(_ id: ChatSummary.ID) {
        all.removeAll { $0.id == id }
        (books[id], standing[id], unsent[id], questions[id], atHand[id]) = (nil, nil, nil, nil, nil)
        over.removeAll { $0.chat == id }
        for (request, under) in requests where under.chat == id {
            requests[request] = nil
            unwanted.insert(request)
        }
        erased.insert(id)
        change(nil)
    }

    private func dropOldest() {
        for chat in all.dropFirst(Self.most) where standing[chat.id] == nil { remove(chat.id) }
    }

    /// What the memory has forgotten is not to be read here either: every request that speaks of it goes, with all that came of it.
    func forget(_ forgotten: Forgotten) {
        guard shelf != nil else { return unheard.append(forgotten) }
        for chat in all {
            let wasOpen = books[chat.id] != nil, book = book(of: chat.id)
            let left = Self.leaving(book.entries, after: forgotten)
            if left.isEmpty, standing[chat.id] == nil {
                remove(chat.id)
            } else if left.count < book.entries.count || forgotten.concerns(chat.title) || forgotten.concerns(chat.line) {
                book.entries = left
                if let at = all.firstIndex(where: { $0.id == chat.id }) { (all[at].title, all[at].line) = (Self.title(in: left), Self.line(in: left)) }
                change(chat.id)
            } else if !wasOpen {
                close(chat.id)
            }
        }
    }

    static func leaving(_ entries: [ChatEntry], after forgotten: Forgotten) -> [ChatEntry] {
        // one exchange begins with his words
        var exchanges: [[ChatEntry]] = []
        for entry in entries {
            if case .said = entry.kind { exchanges.append([entry]) } else if exchanges.isEmpty { exchanges.append([entry]) } else { exchanges[exchanges.count - 1].append(entry) }
        }
        return exchanges.filter { exchange in !exchange.contains { entry in entry.texts.contains(where: forgotten.concerns) } }.flatMap(\.self)
    }

    private static func title(in entries: [ChatEntry]) -> String { entries.lazy.compactMap { if case let .said(words, _) = $0.kind { title(of: words) } else { nil } }.first ?? "" }

    private static func line(in entries: [ChatEntry]) -> String {
        entries.reversed().lazy.compactMap { if case let .told(text) = $0.kind { Markdown.opening(text) } else { nil } }.first ?? ""
    }

    // MARK: on the disk

    /// What has changed: a chat and the list, or only the list.
    private func change(_ id: ChatSummary.ID?) {
        changed.formUnion([id, nil])
        guard shelf != nil, writing == nil else { return }
        writing = Task {
            var isWritten = true
            // what did not work is tried again with the next change
            while isWritten, !changed.isEmpty {
                // steps come one after the other, and are written down together
                try? await Task.sleep(for: .milliseconds(250))
                isWritten = await write()
            }
            writing = nil
        }
    }

    /// False if it did not work.
    @discardableResult
    func write() async -> Bool {
        // one after the other, or what is being written now would bring back what he has deleted since
        let write = Task { [lastWrite] in
            _ = await lastWrite?.value
            return await writeDown()
        }
        lastWrite = write
        return await write.value
    }

    private func writeDown() async -> Bool {
        guard let shelf, !changed.isEmpty else { return true }
        // one that he has deleted while he looked at it may have begun anew
        let now = changed, gone = erased.subtracting(all.map(\.id)), index = Index(chats: all, groups: groups)
        (changed, erased) = ([], [])
        let written = now.compactMap(\.self).compactMap { id in books[id].map { (id, $0.entries) } }
        let withoutPictures = Set(all.dropFirst(Self.mostWithPictures).filter { standing[$0.id] == nil }.map(\.id.uuidString))
        let trouble = await Task.detached { () -> String? in
            do {
                for (id, entries) in written { try shelf.write(entries, as: id.uuidString) }
                try shelf.write(index, as: "index")
                // only after that: what the list does not know is erased when the app begins
                let gone = Set(gone.map(\.uuidString))
                for name in shelf.names {
                    let parts = name.split(separator: ".", maxSplits: 1).map(String.init)
                    if gone.contains(parts[0]) || parts.count > 1 && withoutPictures.contains(parts[0]) { try shelf.erase(name) }
                }
                return nil
            } catch { return "\(type(of: error))" }
        }.value
        if let trouble {
            // it is nowhere else, so its book stays open
            (changed, erased) = (changed.union(now), erased.union(gone))
            onNote("chats are not written down: \(trouble)")
            return false
        }
        for (id, _) in written { close(id) }
        return true
    }
}

extension ChatEntry {
    /// All that can be read in it.
    var texts: [String] {
        switch kind {
        case let .said(words, pictures): [words] + pictures.map(\.name)
        case let .steps(steps): steps.flatMap { [$0.text, $0.picture?.name ?? ""] }
        case let .told(text), let .failed(text): [text]
        case let .asked(inquiry, .words(words)): [inquiry.question, inquiry.place, inquiry.content, words]
        case let .asked(inquiry, _): [inquiry.question, inquiry.place, inquiry.content]
        case let .note(from, to, text): [from, to, text]
        }
    }
}

extension Doing {
    /// Whether it is done on the screen, so that nobody else can have it meanwhile.
    var needsScreen: Bool {
        switch self {
        case .opening, .pressing, .writing, .reading, .waiting: true
        case .thinking, .searching, .planning, .phone: false
        }
    }
}
