#if DEBUG
import Foundation
import Network
import Synchronization

/// Stands in for whoever thinks, on this device only: gives one answer after the other, each after the same while, in the way of OpenAI's streamed
/// chat completions. After the last one it answers with that again.
final class RehearsedModel: Sendable {
    private let listener: NWListener
    private let asked = Mutex(0)

    /// How often it was asked.
    var questions: Int { asked.withLock { $0 } }

    init(says answers: [String], after time: Duration) throws {
        listener = try NWListener(using: .tcp, on: .any)
        listener.newConnectionHandler = { [weak self] connection in
            // nobody but this device
            guard case let .hostPort(host, _) = connection.endpoint, "\(host)".hasPrefix("127.0.0.1") else { return connection.cancel() }
            connection.start(queue: .global())
            connection.receive(minimumIncompleteLength: 1, maximumLength: 1 << 20) { _, _, _, _ in
                guard let self else { return connection.cancel() }
                let turn = self.asked.withLock { count in
                    count += 1
                    return count - 1
                }
                Task {
                    try? await Task.sleep(for: time)
                    connection.send(content: Self.response(answers[min(turn, answers.count - 1)]), completion: .contentProcessed { _ in connection.cancel() })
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

    private static func response(_ answer: String) -> Data {
        let content = (try? JSONEncoder().encode(answer + "\n")).map { String(decoding: $0, as: UTF8.self) } ?? "\"\""
        let news = "data: {\"choices\":[{\"delta\":{\"content\":\(content)}}]}\n\ndata: [DONE]\n\n"
        return Data("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: \(news.utf8.count)\r\nConnection: close\r\n\r\n\(news)".utf8)
    }
}
#endif
