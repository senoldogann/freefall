import Foundation
import FreefallHere
import Looks
import Observation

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
    /// Where it writes down what it does. Without that it does nothing that must not happen twice.
    @ObservationIgnored var place: () throws -> BookPlace = { throw BookPlace.Trouble.noFolder("none") }
    /// Gives the engine the key and says who is to think. Nil if nobody can be asked.
    @ObservationIgnored var thinker: () -> OwnMind.Wire? = { nil }
    /// For the log. Nothing of a request is in it.
    @ObservationIgnored var onNote: (String) -> Void = { _ in }
    /// Where the made-up model of a test answers. Nobody else is asked yet.
    @ObservationIgnored var rehearsedModel: String?

    /// Whose turn it is, from the moment it was asked to begin. Until its last line nobody else gets this request, and it takes no other.
    private(set) var request: String?
    /// Whether the engine has it. Before that it can still be taken back without a word.
    @ObservationIgnored private var hasBegun = false
    @ObservationIgnored private var hasBook = false
    /// What the hands did last. One thing after the other, also from one request to the next.
    @ObservationIgnored private var hands: Task<Void, Never>?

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
        let id: String
        let words: String
        let is_called: Bool
        let by_phrase: Bool
        let mode: TrustMode
        let local_time: String
        let rehearsed_model: String?
        let thinker: OwnMind.Wire?
    }

    /// Whether it does this. Unless it has begun, nothing was done.
    func begin(_ errand: Errand, mode: TrustMode) async -> Beginning {
        guard request == nil else { return .busy }
        let id = errand.id.uuidString
        // before the first wait, or somebody else could take it meanwhile
        (request, hasBegun) = (id, false)
        let beginning = await start(errand, id, mode)
        if beginning != .begun, request == id { request = nil }
        return beginning
    }

    private func start(_ errand: Errand, _ id: String, _ mode: TrustMode) async -> Beginning {
        guard isAlone() else { return .notAlone }
        guard isReady(), let apps = await apps() else { return .notReady }
        // all of it may have changed while the list came
        guard request == id else { return .takenBack }
        guard isAlone() else { return .notAlone }
        guard isReady() else { return .notReady }
        let wish = Request(
            id: id, words: errand.text, is_called: errand.isCalled, by_phrase: errand.byPhrase, mode: mode,
            local_time: WireSettings.local(.now), rehearsed_model: rehearsedModel,
            // a made-up model answers for nothing, and then no key is touched
            thinker: rehearsedModel == nil ? thinker() : nil
        )
        guard let head = (try? JSONEncoder().encode(wish)).map({ String(decoding: $0, as: UTF8.self) }), head.hasSuffix("}") else { return .beyondIt }
        openBook()
        let (lines, told) = AsyncStream<String>.makeStream()
        let context = Unmanaged.passRetained(Told(told))
        guard freefall_here_begin(String(head.dropLast()) + #","apps":\#(apps)}"#, tell, context.toOpaque()) else {
            context.release()
            return .beyondIt
        }
        hasBegun = true
        Task {
            for await line in lines { take(line, about: id) }
            request = nil
        }
        return .begun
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
            let reply = isReady() ? await work(op) : #"{"kind":"error","text":"the phone is locked, and only its owner can open it"}"#
            guard request == id else { return }
            // an answer that nobody can read must not leave it waiting for ever
            if !answer(number, with: reply) { _ = answer(number, with: #"{"kind":"error","text":"the answer of the hands was unreadable"}"#) }
        }
    }

    private func answer(_ number: Int, with reply: String) -> Bool { freefall_here_hear(#"{"type":"bridge_result","id":\#(number),"reply":\#(reply)}"#) }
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
    if ["done", "answer", "failed"].contains(where: { text.hasPrefix(#"{"type":"\#($0)""#) }) {
        told.takeUnretainedValue().lines.finish()
        told.release()
    }
}
