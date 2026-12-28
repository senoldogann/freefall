import Foundation
import Network
import Synchronization
import Testing

@testable import Freefall

/// The agent inside the app, with made-up hands and a made-up model: no Mac, no phone, no key.
@MainActor
@Suite("The agent in the app", .serialized)
struct HereTests {
    private let assistant = Assistant.shared

    private func wait(for what: Comment, _ isTrue: () -> Bool) async throws {
        for _ in 0..<300 where !isTrue() { try await Task.sleep(for: .milliseconds(50)) }
        try #require(isTrue(), what)
    }

    /// What the tunnel would say, and what it was asked.
    @MainActor
    private final class Hands {
        private(set) var asked: [String] = []
        private static let screen = #"{"kind":"screen","screen":{"app":"Notes","bundle_id":"com.apple.mobilenotes","frame":{"x":0,"y":0,"width":440,"height":956},"return_key":null,"keyboard_top":null,"return_object":null,"is_loading":false,"has_secret":false,"has_masked_number":false,"back":null,"items":[],"skeleton":[]},"secrets":[],"is_still":true}"#

        func work(_ op: String) -> String {
            asked.append(op)
            if op.hasPrefix(#"{"op":"is_locked""#) { return #"{"kind":"bool","value":false}"# }
            if op.hasPrefix(#"{"op":"read_front""#) { return Self.screen }
            if op.hasPrefix(#"{"op":"perform""#) { return #"{"kind":"bool","value":true}"# }
            return #"{"kind":"ok"}"#
        }
    }

    /// Answers every question with one line, after a while, as a model does that speaks OpenAI's way.
    private final class Model: Sendable {
        let listener: NWListener
        let questions = Mutex(0)

        init(says line: String, after time: Duration) throws {
            listener = try NWListener(using: .tcp, on: .any)
            listener.newConnectionHandler = { [weak self] connection in
                connection.start(queue: .global())
                connection.receive(minimumIncompleteLength: 1, maximumLength: 1 << 20) { _, _, _, _ in
                    self?.questions.withLock { $0 += 1 }
                    Task {
                        try? await Task.sleep(for: time)
                        let news = "data: {\"choices\":[{\"delta\":{\"content\":\"\(line)\\n\"}}]}\n\ndata: [DONE]\n\n"
                        let answer = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: \(news.utf8.count)\r\nConnection: close\r\n\r\n\(news)"
                        connection.send(content: Data(answer.utf8), completion: .contentProcessed { _ in connection.cancel() })
                    }
                }
            }
            listener.start(queue: .global())
        }

        func address() async throws -> String {
            for _ in 0..<100 where listener.port == nil || listener.port == 0 { try await Task.sleep(for: .milliseconds(20)) }
            return "http://127.0.0.1:\(try #require(listener.port).rawValue)/v1"
        }
    }

    /// Lends the agent these hands for as long as `work` takes.
    private func with(_ hands: Hands, model: String?, _ work: () async throws -> Void) async throws {
        let here = assistant.here
        let (isAlone, isReady, real, apps) = (here.isAlone, here.isReady, here.work, here.apps)
        (here.isAlone, here.isReady, here.work, here.apps, here.rehearsedModel) = ({ true }, { true }, { hands.work($0) }, { #"[{"bundle_id":"com.apple.mobilenotes","name":"Notes","schemes":[]}]"# }, model)
        defer { (here.isAlone, here.isReady, here.work, here.apps, here.rehearsedModel) = (isAlone, isReady, real, apps, nil) }
        try await work()
    }

    @Test("where a Mac may have been paired nothing is begun, or both would press on one screen")
    func notAlone() async throws {
        let hands = Hands()
        try await with(hands, model: nil) {
            assistant.here.isAlone = { false }
            let beginning = await assistant.here.begin(Errand(text: "Telefonu kilitle", isCalled: true, byPhrase: false), mode: .smart)
            #expect(beginning == .notAlone && hands.asked.isEmpty && assistant.here.request == nil)
        }
    }

    @Test("what needs no thought is done without a Mac")
    func known() async throws {
        let hands = Hands()
        try await with(hands, model: nil) {
            assistant.ask("Telefonu kilitle")
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .landed, "\(assistant.status), asked: \(hands.asked)")
            #expect(hands.asked.count { $0.hasPrefix(#"{"op":"perform""#) } == 1, "\(hands.asked)")
            #expect(assistant.past.first?.request == "Telefonu kilitle")
            try await wait(for: "the end of the agent") { assistant.here.request == nil }
        }
    }

    @Test("what needs a thought is told as before while nobody thinks here")
    func unknown() async throws {
        let hands = Hands()
        try await with(hands, model: nil) {
            assistant.ask("Bu sayfada ne yazıyor")
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .failed && assistant.status.contains("Mac") && hands.asked.isEmpty)
        }
    }

    @Test("a model that takes longer than anybody waits for a Mac is waited for, and answers once")
    func slowThought() async throws {
        let hands = Hands(), model = try Model(says: #"answer \"Bu sayfa boş.\""#, after: .seconds(9))
        defer { model.listener.cancel() }
        try await with(hands, model: model.address()) {
            assistant.ask("Bu sayfada ne yazıyor")
            try await Task.sleep(for: .seconds(8.5))
            #expect(assistant.phase == .working && !assistant.status.contains("Mac"), "\(assistant.status)")
            try await wait(for: "an answer") { !assistant.phase.isBusy }
            #expect(assistant.phase == .landed && assistant.status == "Bu sayfa boş.", "\(assistant.status)")
            #expect(model.questions.withLock { $0 } == 1)
        }
    }

    @Test("whoever stops it hears nothing of it any more, and the next request is done")
    func stopped() async throws {
        let hands = Hands(), model = try Model(says: #"answer \"Geç kaldım.\""#, after: .seconds(2))
        defer { model.listener.cancel() }
        try await with(hands, model: model.address()) {
            assistant.ask("Bu sayfada ne yazıyor")
            try await wait(for: "the question") { model.questions.withLock { $0 } == 1 }
            assistant.stop()
            try await wait(for: "the end of the agent") { assistant.here.request == nil }
            #expect(assistant.phase == .idle && assistant.past.first?.answer != "Geç kaldım.")
            assistant.ask("Telefonu kilitle")
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .landed, "\(assistant.status)")
        }
    }

    private static let lock = Errand(text: "Telefonu kilitle", isCalled: true, byPhrase: false)

    @Test("while the list of apps is on its way the request is taken: a Mac that is paired meanwhile gets it whole, and a stop takes it back")
    func beforeItBegins() async throws {
        let hands = Hands()
        try await with(hands, model: nil) {
            let here = assistant.here, apps = here.apps
            for (change, expected) in [({ here.isAlone = { false } }, Here.Beginning.notAlone), ({ here.hear(.stop(Self.lock.id.uuidString)) }, .takenBack)] {
                here.isAlone = { true }
                here.apps = {
                    #expect(here.request == Self.lock.id.uuidString)
                    let second = await here.begin(Errand(text: "Feneri aç", isCalled: true, byPhrase: false), mode: .smart)
                    #expect(second == .busy)
                    change()
                    return await apps()
                }
                let beginning = await here.begin(Self.lock, mode: .smart)
                #expect(beginning == expected && here.request == nil && hands.asked.isEmpty)
            }
        }
    }

    @Test("stopped and said again at once, it is done once, after the press that was on its way")
    func stoppedAndSaidAgain() async throws {
        let hands = Hands()
        try await with(hands, model: nil) {
            var isPressing = false
            assistant.here.work = { op in
                guard op.hasPrefix(#"{"op":"perform""#) else { return hands.work(op) }
                #expect(!isPressing, "two hands at once")
                isPressing = true
                try? await Task.sleep(for: .milliseconds(2_500))
                isPressing = false
                return hands.work(op)
            }
            assistant.ask("Telefonu kilitle")
            try await wait(for: "a press on its way") { isPressing }
            assistant.stop()
            assistant.ask("Telefonu kilitle")
            try await wait(for: "a word about why it takes so long") { assistant.status == "Öncekini bitiriyorum" }
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .landed, "\(assistant.status), asked: \(hands.asked)")
            try await wait(for: "the end of the agent") { assistant.here.request == nil }
            #expect(!isPressing)
        }
    }

    @Test("hands whose answer nobody can read end the request, and it does not wait for ever")
    func unreadable() async throws {
        let hands = Hands()
        try await with(hands, model: nil) {
            assistant.here.work = { _ in "" }
            assistant.ask("Telefonu kilitle")
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .failed)
        }
    }
}
