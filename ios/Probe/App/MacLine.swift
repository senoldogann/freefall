import Foundation
import Network

/// One call to the Mac (`freefall probe`), with the greeting of Freefall itself and the key only its app has. It fetches the record this
/// phone lets the Mac in with, or tells what the trial came to.
@MainActor
enum MacLine {
    enum Failure: LocalizedError {
        case noKey, noMac, silent, stranger

        var errorDescription: String? {
            switch self {
            case .noKey: "Freefall'ın anahtarını bulamadım. Bu telefonda Freefall kurulu olmalı."
            case .noMac: "Mac'inin adresi bu denemede yok."
            case .silent: "Mac'ine ulaşamadım. Tailscale açık mı?"
            case .stranger: "Mac kendini kanıtlayamadı."
            }
        }
    }

    private struct Line: Decodable { let type: String, nonce: String?, proof: String?, record: String? }
    private static let port: NWEndpoint.Port = 47813

    static func record() async throws -> Data {
        try await call(hasIntroduction: false) { line in
            while true {
                let next = try await line.next()
                if next.type == "introduction", let record = next.record.flatMap({ Data(base64Encoded: $0) }) { return record }
            }
        }
    }

    static func tell(_ report: String) async throws {
        try await call(hasIntroduction: true) { line in
            for text in report.split(separator: "\n") { try await line.send(["type": "note", "text": String(text)]) }
            // answered only after everything before it was read
            try await line.send(["type": "ping"])
            while try await line.next().type != "pong" {}
        }
    }

    private static func call<Result>(hasIntroduction: Bool, _ talk: (Wire) async throws -> Result) async throws -> Result {
        guard let key = Key.load() else { throw Failure.noKey }
        guard let mac = Bundle.main.object(forInfoDictionaryKey: "FreefallMac") as? String, !mac.isEmpty else { throw Failure.noMac }
        let wire = Wire(NWConnection(host: NWEndpoint.Host(mac), port: port, using: .tcp))
        // whoever waits for a line hears it when the connection is ended
        let limit = Task {
            try await Task.sleep(for: .seconds(15))
            wire.end()
        }
        defer {
            limit.cancel()
            wire.end()
        }
        try await wire.open()
        let nonce = Key.nonce()
        try await wire.send(["type": "hello", "nonce": nonce, "is_paired": true, "has_introduction": hasIntroduction])
        let hello = try await wire.next()
        guard hello.type == "hello", let theirs = hello.nonce, let proof = hello.proof, key.accepts(proof, of: "mac-call", for: nonce) else { throw Failure.stranger }
        try await wire.send(["type": "proof", "proof": key.proof(of: "app-call", for: theirs)])
        guard try await wire.next().type == "ready" else { throw Failure.stranger }
        return try await talk(wire)
    }

    @MainActor
    private final class Wire {
        private let connection: NWConnection
        private var received = Data()

        init(_ connection: NWConnection) { self.connection = connection }

        /// Without an answer the connection is ended after a while, and whoever waits for it hears that.
        func open() async throws {
            let connection = connection
            let states = AsyncStream<NWConnection.State> { states in
                connection.stateUpdateHandler = { states.yield($0) }
                connection.start(queue: .main)
            }
            let limit = Task {
                try await Task.sleep(for: .seconds(8))
                connection.cancel()
            }
            defer { limit.cancel() }
            for await state in states {
                if case .ready = state { return }
                if case .failed = state { throw Failure.silent }
                if case .cancelled = state { throw Failure.silent }
            }
            throw Failure.silent
        }

        func end() { connection.cancel() }

        func send(_ fields: [String: any Sendable]) async throws {
            let line = try JSONSerialization.data(withJSONObject: fields) + [0x0A]
            try await withCheckedThrowingContinuation { (sent: CheckedContinuation<Void, any Error>) in
                connection.send(content: line, completion: .contentProcessed { error in
                    if let error { sent.resume(throwing: error) } else { sent.resume() }
                })
            }
        }

        func next() async throws -> Line {
            while true {
                if let end = received.firstIndex(of: 0x0A) {
                    let line = Data(received[..<end])
                    received = Data(received[received.index(after: end)...])
                    return try JSONDecoder().decode(Line.self, from: line)
                }
                let more = try await withCheckedThrowingContinuation { (came: CheckedContinuation<Data, any Error>) in
                    connection.receive(minimumIncompleteLength: 1, maximumLength: 65_536) { data, _, _, error in
                        if let data, !data.isEmpty { came.resume(returning: data) } else { came.resume(throwing: error ?? Failure.silent) }
                    }
                }
                received += more
            }
        }
    }
}
