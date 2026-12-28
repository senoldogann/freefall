import Foundation
import Testing

@testable import Freefall

@MainActor
@Suite("An order is written down before it is done")
struct OrdersTests {
    private let done = ToMac.Outcome(isDone: true, text: "fixture")
    private let previous = Data(#"[{"id":"old","outcome":{"isDone":true,"text":"fixture"}}]"#.utf8)

    private func folder() throws -> URL {
        let directory = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
        return directory
    }

    private func wire(_ outcome: ToMac.Outcome?) throws -> String {
        String(decoding: try JSONEncoder().encode(ToMac.did("fixture", try #require(outcome))), as: UTF8.self)
    }

    @Test("a failed first write refuses the order without calling the work")
    func writeRefused() async throws {
        let directory = try folder()
        defer { try? FileManager.default.removeItem(at: directory) }
        let file = directory.appending(path: "orders.json")
        try previous.write(to: file)
        let orders = Orders(file: file) { _ in }
        var calls = 0
        let saved = await orders.outcome(of: "old") { calls += 1; return done }.value
        #expect(saved == done && calls == 0)
        // The shelf was read successfully; a directory cannot be replaced by an atomic file write.
        try FileManager.default.removeItem(at: file)
        try FileManager.default.createDirectory(at: file, withIntermediateDirectories: false)
        let result = await orders.outcome(of: "new") { calls += 1; return done }.value
        #expect(result?.isDone == false)
        #expect(try !wire(result).contains("prior_unknown"))
        #expect(calls == 0)
    }

    @Test("a temporarily unreadable shelf is read again and its old answer survives")
    func unavailable() async throws {
        let directory = try folder()
        defer { try? FileManager.default.removeItem(at: directory) }
        let file = directory.appending(path: "orders.json")
        try FileManager.default.createDirectory(at: file, withIntermediateDirectories: false)
        let orders = Orders(file: file) { _ in }
        var calls = 0
        let refused = await orders.outcome(of: "old") { calls += 1; return done }.value
        #expect(refused?.isDone == false)
        #expect(try wire(refused).contains(#""prior_unknown":true"#))
        try FileManager.default.removeItem(at: file)
        try previous.write(to: file)
        let restored = await orders.outcome(of: "old") { calls += 1; return done }.value
        #expect(restored == done)
        #expect(calls == 0)
        #expect(try Data(contentsOf: file) == previous)
    }

    @Test("what another version has left there keeps nobody from anything")
    func otherVersion() async throws {
        let directory = try folder()
        defer { try? FileManager.default.removeItem(at: directory) }
        let file = directory.appending(path: "orders.json")
        try Data("not an order list".utf8).write(to: file)
        var problems = 0
        let orders = Orders(file: file) { _ in problems += 1 }
        #expect(await orders.outcome(of: "new") { done }.value == done)
        #expect(problems == 1)
    }

    @Test("a question never opens the receipt shelf, even for a previously seen number")
    func questionsDoNotNeedReceipts() async throws {
        let directory = try folder()
        defer { try? FileManager.default.removeItem(at: directory) }
        let file = directory.appending(path: "orders.json")
        try previous.write(to: file)
        var opens = 0
        func shelf() -> Orders {
            opens += 1
            return Orders(file: file) { _ in }
        }
        let result1 = ToMac.Outcome(isDone: true, text: "first")
        let result2 = ToMac.Outcome(isDone: true, text: "second")
        let first = await Assistant.outcome(for: .answer("fixture"), id: "old", using: shelf()) { result1 }.value
        let second = await Assistant.outcome(for: .answer("fixture"), id: "old", using: shelf()) { result2 }.value
        #expect(first == result1 && second == result2)
        #expect(opens == 0)
        #expect(try Data(contentsOf: file) == previous)
    }

    @Test("a new shelf records the intention before work and the answer survives reopening")
    func coldReplay() async throws {
        let directory = try folder()
        defer { try? FileManager.default.removeItem(at: directory) }
        let file = directory.appending(path: "orders.json")
        let orders = Orders(file: file) { _ in }
        var calls = 0
        let first = await orders.outcome(of: "once") {
            let reopened = Orders(file: file) { _ in }
            let pending = await reopened.outcome(of: "once") { calls += 1; return done }.value
            #expect(pending == nil)
            calls += 1
            return done
        }.value
        let reopened = Orders(file: file) { _ in }
        let second = await reopened.outcome(of: "once") { calls += 1; return done }.value
        #expect(first == done && second == done)
        #expect(calls == 1)
    }
}
