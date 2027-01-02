#if DEBUG
import Foundation
import Network
import Synchronization

/// Stands in for whoever thinks, on this device only: gives one answer after the other, each after the same while, in the way of OpenAI's streamed
/// chat completions. After the last one it answers with that again. For several requests at once it can choose by what it is asked.
final class RehearsedModel: Sendable {
    private let listener: NWListener
    private let asked = Mutex<[String]>([])

    /// How often it was asked.
    var questions: Int { asked.withLock { $0.count } }
    /// What it was told the last time.
    var heard: String { asked.withLock { $0.last ?? "" } }

    convenience init(says answers: [String], after time: Duration) throws {
        try self.init(after: time) { turn, _ in answers[min(turn, answers.count - 1)] }
    }

    convenience init(after time: Duration, answer: @escaping @Sendable (Int, String) -> String) throws {
        try self.init(after: { _ in time }, answer: answer)
    }

    /// `time` is told what it is asked, and `answer` also how often it was asked before.
    init(after time: @escaping @Sendable (String) -> Duration, answer: @escaping @Sendable (Int, String) -> String) throws {
        listener = try NWListener(using: .tcp, on: .any)
        listener.newConnectionHandler = { [weak self] connection in
            // nobody but this device
            guard case let .hostPort(host, _) = connection.endpoint, "\(host)".hasPrefix("127.0.0.1") else { return connection.cancel() }
            connection.start(queue: .global())
            Self.read(connection, after: Data()) { [weak self] question in
                guard let self else { return connection.cancel() }
                let turn = self.asked.withLock { asked in
                    asked.append(question)
                    return asked.count - 1
                }
                Task {
                    try? await Task.sleep(for: time(question))
                    connection.send(content: Self.response(answer(turn, question)), completion: .contentProcessed { _ in connection.cancel() })
                }
            }
        }
        listener.start(queue: .global())
    }

    /// `nil` if it cannot be asked.
    func address() async -> String? {
        for _ in 0..<100 where listener.port == nil || listener.port == 0 { try? await Task.sleep(for: .milliseconds(20)) }
        return listener.port.map { "http://127.0.0.1:\($0.rawValue)/v1" }
    }

    func end() { listener.cancel() }

    /// All of a question, which may come in pieces.
    private static func read(_ connection: NWConnection, after before: Data, then hear: @escaping @Sendable (String) -> Void) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 1 << 20) { more, _, isOver, error in
            let all = before + (more ?? Data())
            guard isOver || error != nil || isWhole(all) else { return read(connection, after: all, then: hear) }
            hear(String(decoding: all, as: UTF8.self))
        }
    }

    private static func isWhole(_ request: Data) -> Bool {
        guard let end = request.firstRange(of: Data("\r\n\r\n".utf8)) else { return false }
        let head = String(decoding: request[..<end.lowerBound], as: UTF8.self).lowercased().components(separatedBy: "\r\n")
        let length = head.first { $0.hasPrefix("content-length:") }.flatMap { Int($0.dropFirst("content-length:".count).trimmingCharacters(in: .whitespaces)) }
        return request.distance(from: end.upperBound, to: request.endIndex) >= length ?? 0
    }

    private static func response(_ answer: String) -> Data {
        let content = (try? JSONEncoder().encode(answer + "\n")).map { String(decoding: $0, as: UTF8.self) } ?? "\"\""
        let news = "data: {\"choices\":[{\"delta\":{\"content\":\(content)}}]}\n\ndata: [DONE]\n\n"
        return Data("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: \(news.utf8.count)\r\nConnection: close\r\n\r\n\(news)".utf8)
    }
}
#endif
