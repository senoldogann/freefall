import Foundation
import FreefallHere
import Looks
import Observation
import Reflex

/// The agent inside this app (`mac/src/here.rs`), for a phone that no Mac has ever been paired with. It speaks the lines of the Mac, so the
/// assistant hears from it as it hears from a Mac, and its hands are the tunnel. Up to three requests at once, of which one has the screen at a time: the engine sees to that.
@MainActor
@Observable
final class Here {
    /// Whether it is certain that no Mac was ever paired. Two of them must not press on one screen.
    @ObservationIgnored var isAlone: () -> Bool = { false }
    /// Whether the hands can do anything now.
    @ObservationIgnored var isReady: () -> Bool = { false }
    /// Does one thing on the phone (`BridgeOp`) and returns what the engine of the tunnel says.
    @ObservationIgnored var work: (String) async -> String = { _ in "" }
    /// All apps of the phone as a JSON array. Nil if they cannot be told.
    @ObservationIgnored var apps: () async -> String? = { nil }
    @ObservationIgnored var onMessage: (FromMac) -> Void = { _ in }
    /// Nobody has to think about these words, which he may still be saying.
    @ObservationIgnored var onKnown: (String) -> Void = { _ in }
    /// Where it writes down what it does. Without that it does nothing that must not happen twice.
    @ObservationIgnored var place: () throws -> BookPlace = { throw BookPlace.Trouble.noFolder("none") }
    /// Gives the engine the key and says who is to think. Nil if nobody can be asked.
    @ObservationIgnored var thinker: () -> OwnMind.Wire? = { nil }
    /// What there is in the vault, by name.
    @ObservationIgnored var vault: () -> [Vault.Wire] = { [] }
    /// What is in a part of an entry of it, by the names of both, if he has agreed to that for this request. Once.
    @ObservationIgnored var take: (_ part: String, _ entry: String, _ request: String) -> String? = { _, _, _ in nil }
    /// This request is over, or rests.
    @ObservationIgnored var onEnd: (String) -> Void = { _ in }
    /// For the log. Nothing of a request is in it.
    @ObservationIgnored var onNote: (String) -> Void = { _ in }
    /// Where the made-up model of a test answers. Nobody else is asked yet.
    @ObservationIgnored var rehearsedModel: String?

    /// As many as the engine takes (`engine/src/lib.rs`).
    static let most = 3

    /// What it is at, by number, from the moment it was asked to begin until the last line, and whether the engine has it. Before that it can still be taken back without a word.
    private var requests: [String: Bool] = [:]
    /// What he has added to one before the engine has it.
    @ObservationIgnored private var added: [String: [ToMac]] = [:]
    @ObservationIgnored private var hasBook = false
    /// What the hands did last. One thing after the other, whichever request it is for.
    @ObservationIgnored private var hands: Task<Void, Never>?
    /// What was done last with what a Mac has learned.
    @ObservationIgnored private var learning: Task<String?, Never>?
    /// What was done for the sentence that is being said.
    @ObservationIgnored private var ahead = Ahead()
    /// Which one that is. What was begun for another one does nothing any more and leaves nothing behind.
    @ObservationIgnored private var sentence = 0
    @ObservationIgnored private var isLooking = false

    private struct Ahead {
        /// The page he looks at as the tunnel tells it, and when reading it began.
        var seen: (page: String, since: ContinuousClock.Instant)?
        var looked: ContinuousClock.Instant?
        /// The app that was opened because he named it.
        var opened: String?
    }

    enum Beginning {
        case begun
        /// He stopped it before it had begun.
        case takenBack
        /// It is at as many as it can.
        case busy
        /// A Mac may be there by now, or the hands cannot do anything.
        case notAlone, notReady
        /// It needs somebody who thinks.
        case beyondIt
    }

    private struct Request: Encodable {
        /// In it he is answered, and whoever thinks is told of it.
        let language = Language.now.rawValue
        let id: String
        let words: String
        let is_called: Bool
        let by_phrase: Bool
        let mode: TrustMode
        let local_time: String
        /// It is told of helpers and their notes.
        let shows_chats = true
        let rehearsed_model: String?
        let thinker: OwnMind.Wire?
        let plan: KeptPlans.Start?
        let chat: String?
        let before: [Before]
        let answer: Errand.Given?
        let waited_ms: Int
        let vault: [Vault.Wire]
        let attachment: Attachment?

        /// Pictures take a while, and nothing on the screen waits for them.
        @concurrent func encoded() async throws -> String {
            let encoder = JSONEncoder()
            encoder.outputFormatting = .withoutEscapingSlashes
            return String(decoding: try encoder.encode(self), as: UTF8.self)
        }
    }

    /// The engine wants this field filled from the vault. It has only the names.
    private struct Fill: Decodable {
        let field: Field
        let entry: String
        let part: String
    }

    /// What the tunnel hears instead.
    private struct TypeHidden: Encodable {
        let op = "type_hidden"
        let field: Field
        let text: String
    }

    /// An element of the screen, as the engine names it (`ObjectRef`).
    private struct Field: Codable {
        let pid: Int64
        let id: UInt64
        let is_app: Bool
    }

    /// What he said and what he heard.
    struct Before: Encodable, Equatable {
        let words: String
        let answer: String
    }

    var isBusy: Bool { !requests.isEmpty }
    var hasRoom: Bool { requests.count < Self.most }
    func isAt(_ request: String) -> Bool { requests[request] != nil }

    /// Whether it does this. Unless it has begun, nothing was done.
    func begin(_ errand: Errand, mode: TrustMode) async -> Beginning {
        let id = errand.id.uuidString
        guard hasRoom, !isAt(id) else { return .busy }
        // before the first wait, or somebody else could take the place meanwhile
        requests[id] = false
        let mine = sentence
        let beginning = await start(errand, id, mode)
        // he may be saying the next one already
        if sentence == mine { forget() }
        if beginning != .begun { requests[id] = nil }
        for message in added.removeValue(forKey: id) ?? [] where beginning == .begun { hear(message, about: id) }
        return beginning
    }

    private func start(_ errand: Errand, _ id: String, _ mode: TrustMode) async -> Beginning {
        guard isAlone() else { return .notAlone }
        guard isReady(), let apps = await apps() else { return .notReady }
        // the page that is just being read, or the app that is just being opened, is the one he speaks about
        await hands?.value
        guard isAt(id) else { return .takenBack }
        let wish = Request(
            id: id, words: errand.text, is_called: errand.isCalled, by_phrase: errand.byPhrase, mode: mode,
            local_time: WireSettings.local(.now), rehearsed_model: rehearsedModel,
            // a made-up model answers for nothing, and then no key is touched
            thinker: rehearsedModel == nil ? thinker() : nil,
            plan: errand.plan, chat: errand.chat?.uuidString, before: errand.before, answer: errand.answer, waited_ms: errand.waited, vault: vault(), attachment: errand.attachment
        )
        guard let head = try? await wish.encoded(), head.hasSuffix("}") else { return .beyondIt }
        // all of it may have changed meanwhile
        guard isAt(id) else { return .takenBack }
        guard isAlone() else { return .notAlone }
        guard isReady() else { return .notReady }
        openBook()
        let seen = seenPage
        let (lines, told) = AsyncStream<String>.makeStream()
        let context = Unmanaged.passRetained(Told(told))
        guard freefall_here_begin(String(head.dropLast()) + #","apps":\#(apps)\#(seen)}"#, tell, context.toOpaque()) else {
            context.release()
            return .beyondIt
        }
        requests[id] = true
        Task {
            for await line in lines { take(line, about: id) }
            onEnd(id)
            requests[id] = nil
        }
        return .begun
    }

    // MARK: while he speaks

    private struct Hearing: Encodable {
        let language = Language.now.rawValue
        let words: String
        let mode: TrustMode
        let looked_ms: Int?
        let opened: String?
    }

    /// What the engine makes of it (`mac/src/here/speaking.rs`).
    private struct Next: Decodable {
        let is_known: Bool
        let opens: String?
    }

    /// He may speak now, about whatever he looks at.
    func listens(mode: TrustMode) {
        forget()
        hears("", mode: mode)
        guard isAlone(), isReady(), rehearsedModel == nil, thinker() != nil else { return }
        // where nobody knows what was spent, nobody is asked
        openBook()
        // the first question goes over this line
        _ = freefall_here_dial()
    }

    /// The sentence is over and nothing came of it, or the next one begins.
    func forget() { (sentence, ahead, isLooking) = (sentence + 1, Ahead(), false) }

    /// He has said so much and goes on. What can be done already is done, and whoever listens is told if nobody has to think about it.
    func hears(_ words: String, mode: TrustMode) {
        guard isAlone(), isReady() else { return }
        let mine = sentence
        Task {
            guard let apps = await apps(), sentence == mine, isAlone(), isReady() else { return }
            let hearing = Hearing(words: words, mode: mode, looked_ms: ahead.looked.map(Self.age), opened: ahead.opened)
            guard let head = (try? JSONEncoder().encode(hearing)).map({ String(decoding: $0, as: UTF8.self) }) else { return }
            guard let line = Self.next(after: String(head.dropLast()) + #","apps":\#(apps)\#(seenPage)}"#),
                  let next = try? JSONDecoder().decode(Next.self, from: Data(line.utf8)) else { return }
            if next.is_known { onKnown(words) }
            guard let op = Self.op(in: line) else { return }
            if let app = next.opens { open(app, op) } else if !isLooking { look(op) }
        }
    }

    private func look(_ op: String) {
        isLooking = true
        ahead.looked = .now
        fulfil(op) { [weak self] reply, since in
            self?.isLooking = false
            // what could not be read is read again by the request itself
            if let reply, reply.hasPrefix(#"{"kind":"screen""#) { self?.ahead.seen = (reply, since) }
        }
    }

    private func open(_ app: String, _ op: String) {
        ahead.opened = app
        onNote("opening early")
        fulfil(op) { [weak self] _, _ in self?.ahead.seen = nil }
    }

    /// The page he looks at and how old it is, as the engine reads both. Empty if nobody has read it.
    private var seenPage: String { ahead.seen.map { #","seen":\#($0.page),"seen_ms":\#(Self.age(of: $0.since))"# } ?? "" }

    /// After whatever the hands are at. If the sentence is over by then nothing is done, and `end` is not called.
    private func fulfil(_ op: String, _ end: @escaping (String?, ContinuousClock.Instant) -> Void) {
        let (before, mine) = (hands, sentence)
        hands = Task {
            await before?.value
            guard sentence == mine else { return }
            let since = ContinuousClock.now
            let reply = isReady() ? await work(op) : nil
            if sentence == mine { end(reply, since) }
        }
    }

    private static func age(of since: ContinuousClock.Instant) -> Int { Int((ContinuousClock.now - since) / .milliseconds(1)) }

    private static func next(after hearing: String) -> String? {
        told { tell, context in freefall_here_ahead(hearing, tell, context) }.first
    }

    /// As it stands there, for the tunnel. It is the last thing in the line.
    private static func op(in line: String) -> String? {
        guard let op = line.range(of: #""op":{"#), line.hasSuffix("}") else { return nil }
        return String(line[line.index(before: op.upperBound)...].dropLast())
    }

    /// Once. A phone that nobody has unlocked since it started keeps it shut, so before the next request it is tried again.
    func openBook() {
        guard !hasBook else { return }
        do {
            let place = try place()
            hasBook = place.key.withUnsafeBytes { freefall_here_open(place.folder.path, $0.bindMemory(to: UInt8.self).baseAddress, $0.count) }
            if !hasBook { onNote("the book of the agent did not open") }
        } catch {
            onNote("the book of the agent has no place: \(error)")
        }
    }

    /// What is planned on this phone, after what nobody started in its time was written down. Nil if the book is shut.
    func plans() -> KeptPlans? {
        openBook()
        let page = Self.told { tell, context in freefall_here_plans(WireSettings.local(.now), Language.now.rawValue, tell, context) }
        return page.first.flatMap { try? JSONDecoder().decode(KeptPlans.self, from: Data($0.utf8)) }
    }

    private struct Crossing: Encodable {
        let place: String
        let edge: PlaceEdge
        let at: String
    }

    /// Has the engine know that he has arrived or left. False: not now, because the book is shut.
    func reached(_ arrival: Arrival) -> Bool {
        openBook()
        let crossing = Crossing(place: arrival.place, edge: arrival.edge, at: WireSettings.local(arrival.at))
        guard let line = try? JSONEncoder().encode(crossing) else { return false }
        return freefall_here_reached(String(decoding: line, as: UTF8.self))
    }

    /// Pauses a plan, lets it go on or takes it away. False: it does not stand there any more as he saw it, or the disk refuses.
    func change(_ plan: Plan, _ kind: PlanChange.Kind) -> Bool {
        openBook()
        guard let line = try? JSONEncoder().encode(PlanChange(plan: plan, kind: kind, localTime: WireSettings.local(.now))) else { return false }
        return freefall_here_change_plan(String(decoding: line, as: UTF8.self))
    }

    /// The jobs that wait for him in the book, after iOS has ended this app meanwhile. The one he asked for first stands first.
    func waiting() -> [Job] {
        openBook()
        let lines = Self.told { tell, context in freefall_here_waiting(WireSettings.local(.now), Language.now.rawValue, tell, context) }
        return lines.compactMap { try? JSONDecoder().decode(FromMac.self, from: Data($0.utf8)).job }
    }

    /// He does not want this job any more, which waits for him: what he is told of it. Nil: none waits under this number, or the disk refuses.
    func giveUp(_ job: String) -> String? {
        openBook()
        let line = Self.told { tell, context in freefall_here_give_up(job, Language.now.rawValue, tell, context) }.first
        return line.flatMap { try? JSONDecoder().decode(FromMac.self, from: Data($0.utf8)) }?.text
    }

    /// Has the engine do what a Mac says about what it has learned, and tells what to answer. Nil if it was no such line. Beside the main thread, because it writes to the
    /// disk, and one line after the other: an old piece must not come after a new one.
    func learned(_ line: String) async -> String? {
        openBook()
        let before = learning
        let mine = Task.detached {
            _ = await before?.value
            return Self.told { tell, context in freefall_here_learned(line, tell, context) }.first
        }
        learning = mine
        return await mine.value
    }

    /// Does what the owner asked on the memory page, also while no request runs, and tells the new page. Nil if it was not done.
    func correct(_ correction: Correction) async -> FromMac? {
        openBook()
        guard let data = try? JSONEncoder().encode(correction) else { return nil }
        let correction = String(decoding: data, as: UTF8.self)
        let before = learning
        let mine = Task.detached { () -> String? in
            _ = await before?.value
            return Self.told { tell, context in freefall_here_correct(correction, Language.now.rawValue, tell, context) }.first
        }
        learning = mine
        return await mine.value.flatMap { try? JSONDecoder().decode(FromMac.self, from: Data($0.utf8)) }
    }

    /// What the engine tells before such a call returns.
    private nonisolated static func told(_ call: (freefall_here_tell, UnsafeMutableRawPointer) -> Bool) -> [String] {
        var lines: [String] = []
        let isTold = withUnsafeMutablePointer(to: &lines) { lines in
            call({ told, lines in
                guard let told, let lines else { return }
                lines.assumingMemoryBound(to: [String].self).pointee.append(String(cString: told))
            }, lines)
        }
        return isTold ? lines : []
    }

    private struct Recount: Encodable {
        let language = Language.now.rawValue
        let id: String
        let said: String
        let told: String
        let steps: [Trail.Recount.Step]
        let rehearsed_model: String?
        let thinker: OwnMind.Wire?
    }

    /// Has whoever thinks name the moments of a request that is over. Nil if nobody can be asked.
    func recount(_ told: Trail.Recount) async -> FromMac? {
        openBook()
        let recount = Recount(id: told.id, said: told.said, told: told.told, steps: told.steps, rehearsed_model: rehearsedModel, thinker: rehearsedModel == nil ? thinker() : nil)
        guard let data = try? JSONEncoder().encode(recount) else { return nil }
        let line = await withCheckedContinuation { (answer: CheckedContinuation<String?, Never>) in
            let context = Unmanaged.passRetained(Waiting(answer))
            // otherwise nobody is ever told
            if !freefall_here_recount(String(decoding: data, as: UTF8.self), once, context.toOpaque()) { context.takeRetainedValue().answer.resume(returning: nil) }
        }
        return line.flatMap { try? JSONDecoder().decode(FromMac.self, from: Data($0.utf8)) }
    }

    /// He speaks, or asks for something else, and that goes first.
    func stopRecount() { freefall_here_recount_stop() }

    /// What the owner or this app has to say to this request.
    func hear(_ message: ToMac, about request: String) {
        if requests[request] == false {
            if case .stop = message { return requests[request] = nil }
            return added[request, default: []].append(message)
        }
        guard let line = try? JSONEncoder().encode(message) else { return }
        _ = freefall_here_hear(request, String(decoding: line, as: UTF8.self))
    }

    private func take(_ line: String, about id: String) {
        if let (number, op) = Link.work(in: Data(line.utf8)) { return work(op, number, for: id) }
        guard var message = try? JSONDecoder().decode(FromMac.self, from: Data(line.utf8)) else { return }
        message.task = id
        onMessage(message)
    }

    private func work(_ op: String, _ number: Int, for id: String) {
        let before = hands
        hands = Task {
            // a press that was on its way when he stopped has to be over before another request looks at the screen
            await before?.value
            guard isAt(id) else { return }
            // whoever holds a locked phone may not be its owner
            let reply = if !isReady() { #"{"kind":"error","text":"the phone is locked, and only its owner can open it"}"# }
                else if let op = opened(op, for: id) { await work(op) }
                else { #"{"kind":"error","text":"the vault is shut"}"# }
            guard isAt(id) else { return }
            // an answer that nobody can read must not leave it waiting for ever
            if !answer(number, with: reply, to: id) { _ = answer(number, with: #"{"kind":"error","text":"the answer of the hands was unreadable"}"#, to: id) }
        }
    }

    /// Only here what is in the vault takes the place of its name, right before it goes to the tunnel. Nil: he has not agreed to it, or it was written already.
    private func opened(_ op: String, for id: String) -> String? {
        guard op.hasPrefix(#"{"op":"fill""#) else { return op }
        guard let fill = try? JSONDecoder().decode(Fill.self, from: Data(op.utf8)), let text = take(fill.part, fill.entry, id) else { return nil }
        return (try? JSONEncoder().encode(TypeHidden(field: fill.field, text: text))).map { String(decoding: $0, as: UTF8.self) }
    }

    private func answer(_ number: Int, with reply: String, to request: String) -> Bool { freefall_here_hear(request, #"{"type":"bridge_result","id":\#(number),"reply":\#(reply)}"#) }
}

/// Is answered once, from a thread of the engine.
private final class Waiting: Sendable {
    let answer: CheckedContinuation<String?, Never>
    init(_ answer: CheckedContinuation<String?, Never>) { self.answer = answer }
}

/// Belongs to no actor, like `tell`.
private nonisolated func once(_ line: UnsafePointer<CChar>?, _ context: UnsafeMutableRawPointer?) {
    guard let context else { return }
    Unmanaged<Waiting>.fromOpaque(context).takeRetainedValue().answer.resume(returning: line.map { String(cString: $0) })
}

/// Lines come from a thread of the engine, one after the other.
private final class Told: Sendable {
    let lines: AsyncStream<String>.Continuation
    init(_ lines: AsyncStream<String>.Continuation) { self.lines = lines }
}

/// Belongs to no actor: Swift ends an app in which a thread of the engine calls something of the main actor.
private nonisolated func tell(_ line: UnsafePointer<CChar>?, _ context: UnsafeMutableRawPointer?) {
    guard let line, let context else { return }
    let told = Unmanaged<Told>.fromOpaque(context), text = String(cString: line)
    told.takeUnretainedValue().lines.yield(text)
    // the last line of all
    if ["done", "answer", "failed", "rests"].contains(where: { text.hasPrefix(#"{"type":"\#($0)""#) }) {
        told.takeUnretainedValue().lines.finish()
        told.release()
    }
}
