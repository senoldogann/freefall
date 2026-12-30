import Foundation
import FreefallHere
import Looks
import Observation
import Reflex

/// The agent inside this app (`mac/src/here.rs`), for a phone that no Mac has ever been paired with. It speaks the lines of the Mac, so the
/// assistant hears from it as it hears from a Mac, and its hands are the tunnel. One request at a time.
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
    /// What he may be going on about. Empty if that was long ago.
    @ObservationIgnored var justNow: () -> [Before] = { [] }
    /// What there is in the vault, by name.
    @ObservationIgnored var vault: () -> [Vault.Wire] = { [] }
    /// What is in a part of an entry of it, by the names of both, if he has agreed to that for this request. Once.
    @ObservationIgnored var take: (_ part: String, _ entry: String, _ request: String) -> String? = { _, _, _ in nil }
    @ObservationIgnored var onEnd: () -> Void = {}
    /// For the log. Nothing of a request is in it.
    @ObservationIgnored var onNote: (String) -> Void = { _ in }
    /// Where the made-up model of a test answers. Nobody else is asked yet.
    @ObservationIgnored var rehearsedModel: String?

    /// Whose turn it is, from the moment it was asked to begin. Until its last line nobody else gets this request, and it takes no other.
    private(set) var request: String?
    /// Whether the engine has it. Before that it can still be taken back without a word.
    @ObservationIgnored private var hasBegun = false
    @ObservationIgnored private var hasBook = false
    /// His next words are not about a plan that he has started.
    @ObservationIgnored private var wasPlan = false
    /// What the hands did last. One thing after the other, also from one request to the next.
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
        /// The last one has not come to its end yet.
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
        let rehearsed_model: String?
        let thinker: OwnMind.Wire?
        let plan: KeptPlans.Time?
        let before: [Before]
        let answer: Errand.Given?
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

    /// Whether it does this. Unless it has begun, nothing was done.
    func begin(_ errand: Errand, mode: TrustMode) async -> Beginning {
        guard request == nil else { return .busy }
        let id = errand.id.uuidString
        // before the first wait, or somebody else could take it meanwhile
        (request, hasBegun) = (id, false)
        let mine = sentence
        let beginning = await start(errand, id, mode)
        // he may be saying the next one already
        if sentence == mine { forget() }
        if beginning != .begun, request == id { request = nil }
        return beginning
    }

    private func start(_ errand: Errand, _ id: String, _ mode: TrustMode) async -> Beginning {
        guard isAlone() else { return .notAlone }
        guard isReady(), let apps = await apps() else { return .notReady }
        // the page that is just being read, or the app that is just being opened, is the one he speaks about
        await hands?.value
        guard request == id else { return .takenBack }
        let wish = Request(
            id: id, words: errand.text, is_called: errand.isCalled, by_phrase: errand.byPhrase, mode: mode,
            local_time: WireSettings.local(.now), rehearsed_model: rehearsedModel,
            // a made-up model answers for nothing, and then no key is touched
            thinker: rehearsedModel == nil ? thinker() : nil,
            plan: errand.plan, before: wasPlan ? [] : justNow(), answer: errand.answer, vault: vault(), attachment: errand.attachment
        )
        guard let head = try? await wish.encoded(), head.hasSuffix("}") else { return .beyondIt }
        // all of it may have changed meanwhile
        guard request == id else { return .takenBack }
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
        (hasBegun, wasPlan) = (true, errand.plan != nil)
        Task {
            for await line in lines { take(line, about: id) }
            onEnd()
            request = nil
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
        guard request == nil, isAlone(), isReady(), rehearsedModel == nil, thinker() != nil else { return }
        // where nobody knows what was spent, nobody is asked
        openBook()
        // the first question goes over this line
        _ = freefall_here_dial()
    }

    /// The sentence is over and nothing came of it, or the next one begins.
    func forget() { (sentence, ahead, isLooking) = (sentence + 1, Ahead(), false) }

    /// He has said so much and goes on. What can be done already is done, and whoever listens is told if nobody has to think about it.
    func hears(_ words: String, mode: TrustMode) {
        guard request == nil, isAlone(), isReady() else { return }
        let mine = sentence
        Task {
            guard let apps = await apps(), sentence == mine, request == nil, isAlone(), isReady() else { return }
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

    /// After whatever the hands are at. `end` is told nothing if a request has begun meanwhile: it does all of that itself. If the sentence is over by
    /// then nothing is done, and `end` is not called.
    private func fulfil(_ op: String, _ end: @escaping (String?, ContinuousClock.Instant) -> Void) {
        let (before, mine) = (hands, sentence)
        hands = Task {
            await before?.value
            guard sentence == mine else { return }
            let since = ContinuousClock.now
            let reply = request == nil && isReady() ? await work(op) : nil
            if sentence == mine { end(reply, since) }
        }
    }

    private static func age(of since: ContinuousClock.Instant) -> Int { Int((ContinuousClock.now - since) / .milliseconds(1)) }

    private static func next(after hearing: String) -> String? {
        told { tell, context in freefall_here_ahead(hearing, tell, context) }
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
        return page.flatMap { try? JSONDecoder().decode(KeptPlans.self, from: Data($0.utf8)) }
    }

    private struct Crossing: Encodable {
        let place: String
        let edge: PlaceEdge
        let at: String
    }

    /// Has the engine know that he has arrived or left. False: not now, because a request is being done or the book is shut.
    func reached(_ arrival: Arrival) -> Bool {
        openBook()
        let crossing = Crossing(place: arrival.place, edge: arrival.edge, at: WireSettings.local(arrival.at))
        guard let line = try? JSONEncoder().encode(crossing) else { return false }
        return freefall_here_reached(String(decoding: line, as: UTF8.self))
    }

    /// Takes a plan away. False: it is still there, because a request is being done or the disk refuses.
    func unplan(_ plan: Int) -> Bool {
        openBook()
        return UInt32(exactly: plan).map { freefall_here_unplan($0) } ?? false
    }

    /// The job that waits for him in the book, after iOS has ended this app meanwhile.
    func waiting() -> Job? {
        guard request == nil else { return nil }
        openBook()
        let line = Self.told { tell, context in freefall_here_waiting(WireSettings.local(.now), Language.now.rawValue, tell, context) }
        return line.flatMap { try? JSONDecoder().decode(FromMac.self, from: Data($0.utf8)) }?.job
    }

    /// Has the engine do what a Mac says about what it has learned, and tells what to answer. Nil if it was no such line. Beside the main thread, because it writes to the
    /// disk, and one line after the other: an old piece must not come after a new one.
    func learned(_ line: String) async -> String? {
        openBook()
        let before = learning
        let mine = Task.detached {
            _ = await before?.value
            return Self.told { tell, context in freefall_here_learned(line, tell, context) }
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
            return Self.told { tell, context in freefall_here_correct(correction, Language.now.rawValue, tell, context) }
        }
        learning = mine
        return await mine.value.flatMap { try? JSONDecoder().decode(FromMac.self, from: Data($0.utf8)) }
    }

    /// The one line that the engine tells before such a call returns.
    private nonisolated static func told(_ call: (freefall_here_tell, UnsafeMutableRawPointer) -> Bool) -> String? {
        var line = ""
        let isTold = withUnsafeMutablePointer(to: &line) { line in
            call({ told, line in
                guard let told, let line else { return }
                line.assumingMemoryBound(to: String.self).pointee = String(cString: told)
            }, line)
        }
        return isTold ? line : nil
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

    /// Has whoever thinks name the moments of a request that is over. Nil if nobody is asked, because a request is being done or nobody can be.
    func recount(_ told: Trail.Recount) async -> FromMac? {
        guard request == nil else { return nil }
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

    /// What the owner or this app has to say to the request that is being done.
    func hear(_ message: ToMac) {
        if case .stop = message, !hasBegun { return request = nil }
        guard let line = try? JSONEncoder().encode(message) else { return }
        _ = freefall_here_hear(String(decoding: line, as: UTF8.self))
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
            // a press that was on its way when he stopped has to be over before the next request looks at the screen
            await before?.value
            guard request == id else { return }
            // whoever holds a locked phone may not be its owner
            let reply = if !isReady() { #"{"kind":"error","text":"the phone is locked, and only its owner can open it"}"# }
                else if let op = opened(op, for: id) { await work(op) }
                else { #"{"kind":"error","text":"the vault is shut"}"# }
            guard request == id else { return }
            // an answer that nobody can read must not leave it waiting for ever
            if !answer(number, with: reply) { _ = answer(number, with: #"{"kind":"error","text":"the answer of the hands was unreadable"}"#) }
        }
    }

    /// Only here what is in the vault takes the place of its name, right before it goes to the tunnel. Nil: he has not agreed to it, or it was written already.
    private func opened(_ op: String, for id: String) -> String? {
        guard op.hasPrefix(#"{"op":"fill""#) else { return op }
        guard let fill = try? JSONDecoder().decode(Fill.self, from: Data(op.utf8)), let text = take(fill.part, fill.entry, id) else { return nil }
        return (try? JSONEncoder().encode(TypeHidden(field: fill.field, text: text))).map { String(decoding: $0, as: UTF8.self) }
    }

    private func answer(_ number: Int, with reply: String) -> Bool { freefall_here_hear(#"{"type":"bridge_result","id":\#(number),"reply":\#(reply)}"#) }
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
