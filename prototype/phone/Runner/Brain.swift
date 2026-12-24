import Foundation

enum BrainError: Error {
    case refused(String)
    case unreadable(String)
}

/// Connection to the brain on the owner's Mac. One connection is one task and one Claude session.
@MainActor
final class Brain {
    struct Address {
        let url: URL
        let token: String
        let model: String
    }

    private struct Hello: Encodable { let token: String; let model: String }
    private struct Step: Encodable { let message: String }
    private struct Reply: Decodable {
        let line: String?
        let end: Bool?
        let error: String?
    }

    private let socket: URLSessionWebSocketTask

    private static let connectionAttempts = 3

    init(address: Address) async throws {
        var attempt = 1
        while true {
            let candidate = URLSession.shared.webSocketTask(with: address.url)
            candidate.resume()
            do {
                try await candidate.send(.string(Self.encoded(Hello(token: address.token, model: address.model))))
                socket = candidate
                return
            } catch {
                NSLog("Freefall: brain connection attempt %d failed: %@", attempt, "\(error)")
                guard attempt < Self.connectionAttempts else { throw error }
                try await Task.sleep(for: .milliseconds(300 * attempt))
                attempt += 1
            }
        }
    }

    /// Calls `onLine` for each action line as soon as it is complete, before the answer has ended.
    func ask(_ message: String, onLine: (String) async throws -> Void) async throws {
        try await socket.send(.string(Self.encoded(Step(message: message))))
        while true {
            let reply = try await receive()
            if let error = reply.error { throw BrainError.refused(error) }
            if reply.end == true { return }
            if let line = reply.line { try await onLine(line) }
        }
    }

    func hangUp() { socket.cancel(with: .normalClosure, reason: nil) }

    private static func encoded(_ value: some Encodable) throws -> String {
        String(decoding: try JSONEncoder().encode(value), as: UTF8.self)
    }

    private func receive() async throws -> Reply {
        guard case let .string(text) = try await socket.receive() else { throw BrainError.unreadable("binary frame") }
        return try JSONDecoder().decode(Reply.self, from: Data(text.utf8))
    }
}
