import Foundation
import FreefallHere
import Looks

/// The agent inside this app (`mac/src/here.rs`), for a phone that no Mac has ever been paired with. It speaks the lines of the Mac, so the
/// assistant hears from it as it hears from a Mac, and its hands are the tunnel. One request at a time.
@MainActor
final class Here {
    /// Whether it is certain that no Mac was ever paired. Two of them must not press on one screen.
    var isAlone: () -> Bool = { false }
    /// Whether the hands can do anything now.
    var isReady: () -> Bool = { false }
    /// Does one thing on the phone (`BridgeOp`) and returns what the engine of the tunnel says.
    var work: (String) async -> String = { _ in "" }
    /// All apps of the phone as a JSON array. Nil if they cannot be told.
    var apps: () async -> String? = { nil }
    var onMessage: (FromMac) -> Void = { _ in }
    /// Where the made-up model of a test answers. Nobody else is asked yet.
    var rehearsedModel: String?

    /// The request that is being done.
    private(set) var request: String?

    private struct Request: Encodable {
        let id: String
        let words: String
        let is_called: Bool
        let by_phrase: Bool
        let mode: TrustMode
        let local_time: String
        let rehearsed_model: String?
    }

    /// Whether it does this. If not, nothing was begun.
    func begin(_ errand: Errand, mode: TrustMode) async -> Bool {
        guard isAlone(), request == nil, isReady(), let apps = await apps(), isAlone(), request == nil, isReady() else { return false }
        let id = errand.id.uuidString
        let wish = Request(
            id: id, words: errand.text, is_called: errand.isCalled, by_phrase: errand.byPhrase, mode: mode,
            local_time: WireSettings.local(.now), rehearsed_model: rehearsedModel
        )
        guard let head = (try? JSONEncoder().encode(wish)).map({ String(decoding: $0, as: UTF8.self) }), head.hasSuffix("}") else { return false }
        let (lines, told) = AsyncStream<String>.makeStream()
        let context = Unmanaged.passRetained(Told(told))
        let hasBegun = freefall_here_begin(String(head.dropLast()) + #","apps":\#(apps)}"#, tell, context.toOpaque())
        guard hasBegun else {
            context.release()
            return false
        }
        request = id
        Task {
            for await line in lines { take(line, about: id) }
            request = nil
        }
        return true
    }

    /// What the owner or this app has to say to it.
    func hear(_ message: ToMac) {
        guard let line = try? JSONEncoder().encode(message) else { return }
        _ = freefall_here_hear(String(decoding: line, as: UTF8.self))
    }

    private func take(_ line: String, about id: String) {
        if let (number, op) = Link.work(in: Data(line.utf8)) {
            Task {
                // whoever holds a locked phone may not be its owner
                let reply = isReady() ? await work(op) : #"{"kind":"error","text":"the phone is locked, and only its owner can open it"}"#
                _ = freefall_here_hear(#"{"type":"bridge_result","id":\#(number),"reply":\#(reply)}"#)
            }
            return
        }
        guard var message = try? JSONDecoder().decode(FromMac.self, from: Data(line.utf8)) else { return }
        message.task = id
        onMessage(message)
    }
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
