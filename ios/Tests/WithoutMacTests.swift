import Foundation
import Testing

@testable import Freefall

/// A simulator has neither a Mac nor, on a server, any sound. What can be done without them has to work there.
@MainActor
@Suite("Without a Mac and without sound", .serialized)
struct WithoutMacTests {
    private let assistant = Assistant.shared

    /// Until something has become true. Whoever asked for it says what is missing.
    private func wait(for what: Comment, _ isTrue: () -> Bool) async throws {
        for _ in 0..<100 where !isTrue() { try await Task.sleep(for: .milliseconds(50)) }
        try #require(isTrue(), what)
    }

    @Test("a request that was typed is answered, and the app stays alive without sound hardware")
    func typed() async throws {
        assistant.ask("saat kaç")
        try await wait(for: "an answer") { assistant.phase == .landed }
        #expect(assistant.status.hasPrefix("Saat"), "\(assistant.status)")
        #expect(assistant.past.first?.request == "saat kaç")
        try await Task.sleep(for: .milliseconds(200))
    }

    @Test("whoever wants to speak reads why that does not work here")
    func spoken() async throws {
        do {
            try await assistant.listen()
            Issue.record("it listens to nobody")
        } catch let failure as Ear.Failure {
            guard case .noMicrophone = failure else { throw failure }
        }
        #expect(assistant.phase == .idle)
    }

    @Test("what the Mac told last can be read without it")
    func lastSeen() async throws {
        let file = KeptFile<[String]>("test-\(UUID().uuidString).json")
        #expect(content(of: file) == nil)
        try await file.write(["müzik", "Spotify"])
        #expect(content(of: file) == ["müzik", "Spotify"])
    }
    private func content(of file: KeptFile<[String]>) -> [String]? {
        if case let .content(found) = file.read() { found } else { nil }
    }
}
