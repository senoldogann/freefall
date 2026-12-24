import Foundation
import Network

enum ToMac: Encodable {
    case hello(nonce: String, isPaired: Bool)
    case proof(String)
    /// What has been understood so far, so that the Mac can get ready before the sentence ends.
    case hearing(String)
    case task(String)
    case consent(Bool)
    case stop
    case unplan(Int)
    /// Something for whoever looks after Freefall, never what the owner said.
    case note(String)

    private enum Key: String, CodingKey {
        case type, text, nonce, proof, id
        case isPaired = "is_paired"
        case isGiven = "is_given"
    }

    func encode(to encoder: any Encoder) throws {
        var fields = encoder.container(keyedBy: Key.self)
        func write(_ type: String, _ text: String) throws {
            try fields.encode(type, forKey: .type)
            try fields.encode(text, forKey: .text)
        }
        switch self {
        case let .hello(nonce, isPaired):
            try fields.encode("hello", forKey: .type)
            try fields.encode(nonce, forKey: .nonce)
            try fields.encode(isPaired, forKey: .isPaired)
        case let .proof(proof):
            try fields.encode("proof", forKey: .type)
            try fields.encode(proof, forKey: .proof)
        case let .consent(isGiven):
            try fields.encode("consent", forKey: .type)
            try fields.encode(isGiven, forKey: .isGiven)
        case .stop: try fields.encode("stop", forKey: .type)
        case let .unplan(id):
            try fields.encode("unplan", forKey: .type)
            try fields.encode(id, forKey: .id)
        case let .hearing(text): try write("hearing", text)
        case let .task(text): try write("task", text)
        case let .note(text): try write("note", text)
        }
    }
}

/// Work for later, as the Mac keeps it.
struct Plan: Decodable, Identifiable, Equatable {
    let id: Int
    let when: String
    let task: String
}

struct FromMac: Decodable {
    enum Kind: String, Decodable { case hello, ready, working, ask, done, answer, failed, report, plans }
    let type: Kind
    let text: String?
    let nonce: String?
    let proof: String?
    /// What a report is about: something that was planned.
    let request: String?
    let hasWorked: Bool?
    let plans: [Plan]?
    let question: String?
    let place: String?
    let content: String?
    let yes: String?

    var inquiry: Inquiry? {
        guard let question, let place, let content, let yes else { return nil }
        return Inquiry(question: question, place: place, content: content, yes: yes)
    }

    private enum CodingKeys: String, CodingKey {
        case type, text, nonce, proof, request, plans, question, place, content, yes
        case hasWorked = "has_worked"
    }
}

/// The Mac's way in. The app listens inside the phone only, so nobody on the network can reach it; a paired Mac comes
/// in through the cable's own channel and has to prove that it knows the key.
@MainActor
final class Link {
    private static let port: NWEndpoint.Port = 47811

    var onMessage: (FromMac) -> Void = { _ in }
    var onChange: (Bool) -> Void = { _ in }

    private var key = Key.load()
    private var listener: NWListener?
    private var mac: NWConnection?
    private var received = Data()
    private var nonce = ""
    private(set) var isConnected = false {
        didSet { if isConnected != oldValue { onChange(isConnected) } }
    }

    var isPaired: Bool { key != nil }

    func isPaired(with other: Key) -> Bool { key == other }

    /// Safe to call again: iOS closes the listener of an app that slept.
    func open() {
        if let listener, case .ready = listener.state { return }
        listener?.cancel()
        let parameters = NWParameters.tcp
        parameters.requiredLocalEndpoint = .hostPort(host: .ipv4(.loopback), port: Self.port)
        parameters.allowLocalEndpointReuse = true
        guard let listener = try? NWListener(using: parameters) else { return }
        listener.newConnectionHandler = { [weak self] connection in
            MainActor.assumeIsolated { self?.accept(connection) }
        }
        listener.start(queue: .main)
        self.listener = listener
    }

    /// Returns false if another Mac is known already.
    func pair(with new: Key) -> Bool {
        if let key { return key == new }
        replace(with: new)
        return true
    }

    func replace(with new: Key) {
        guard new.save() else { return }
        key = new
        mac?.cancel()
    }

    func send(_ message: ToMac) {
        guard isConnected else { return }
        write(message)
    }

    private func write(_ message: ToMac) {
        guard let mac, var line = try? JSONEncoder().encode(message) else { return }
        line.append(0x0A)
        mac.send(content: line, completion: .contentProcessed { _ in })
    }

    private func accept(_ connection: NWConnection) {
        // whoever is in and has proved it stays; a stranger must not be able to push the Mac out
        guard !isConnected else { return connection.cancel() }
        mac?.cancel()
        mac = connection
        received = Data()
        connection.stateUpdateHandler = { [weak self, weak connection] state in
            MainActor.assumeIsolated {
                guard let self, let connection, self.mac === connection else { return }
                switch state {
                case .ready:
                    self.nonce = Key.nonce()
                    self.write(.hello(nonce: self.nonce, isPaired: self.isPaired))
                case .failed, .cancelled:
                    self.isConnected = false
                    self.mac = nil
                default: break
                }
            }
        }
        connection.start(queue: .main)
        receive(from: connection)
    }

    private func receive(from connection: NWConnection) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 65_536) { [weak self, weak connection] data, _, isOver, error in
            MainActor.assumeIsolated {
                guard let self, let connection, self.mac === connection else { return }
                if let data { self.take(data) }
                if isOver || error != nil { connection.cancel() } else { self.receive(from: connection) }
            }
        }
    }

    private func take(_ data: Data) {
        received.append(data)
        while let end = received.firstIndex(of: 0x0A) {
            let line = received[received.startIndex..<end]
            received = Data(received[received.index(after: end)...])
            guard let message = try? JSONDecoder().decode(FromMac.self, from: line) else { continue }
            if isConnected { onMessage(message) } else { greet(message) }
        }
    }

    /// Nothing is said or believed before the other side has proved itself.
    private func greet(_ message: FromMac) {
        guard let key, message.type == .hello, let theirs = message.nonce, let proof = message.proof, key.accepts(proof, of: "mac", for: nonce) else {
            mac?.cancel()
            return
        }
        write(.proof(key.proof(of: "app", for: theirs)))
        isConnected = true
    }
}
