import Foundation
import Looks
import Network
import Reflex

enum ToMac: Encodable {
    struct Outcome: Equatable, Codable {
        let isDone: Bool
        let text: String
    }

    case hello(nonce: String, isPaired: Bool, hasIntroduction: Bool)
    case proof(String)
    /// The owner may speak now, about whatever he looks at.
    case listening
    /// What has been understood so far, so that the Mac can get ready before the sentence ends.
    case hearing(String)
    case task(Errand)
    case consent(Bool)
    /// What came of the order with this number: what to tell the owner, or why it did not work.
    case did(String, Outcome)
    case settings(WireSettings)
    /// The task or job with this number.
    case stop(String)
    case unplan(Int)
    /// What the owner does about something that is remembered.
    case memory(Correction)
    /// What the owner does on the page "Beyin".
    case brain(Brains.Wish)
    /// This phone's address in a private network.
    case place(String)
    /// A button brought the app to the front, where it has nothing to show. The Mac knows which app was there before.
    case stepAside
    /// Something for whoever looks after Freefall, never what the owner said.
    case note(String)
    case ping

    private enum Key: String, CodingKey {
        case type, text, nonce, proof, id, settings, correction, wish, address, orders
        case isPaired = "is_paired"
        case hasIntroduction = "has_introduction"
        case isGiven = "is_given"
        case isDone = "is_done"
    }

    func encode(to encoder: any Encoder) throws {
        var fields = encoder.container(keyedBy: Key.self)
        func write(_ type: String, _ text: String) throws {
            try fields.encode(type, forKey: .type)
            try fields.encode(text, forKey: .text)
        }
        switch self {
        case let .hello(nonce, isPaired, hasIntroduction):
            try fields.encode("hello", forKey: .type)
            try fields.encode(nonce, forKey: .nonce)
            try fields.encode(isPaired, forKey: .isPaired)
            try fields.encode(hasIntroduction, forKey: .hasIntroduction)
            // the Mac may be newer than this app
            try fields.encode(WireOrder.kinds, forKey: .orders)
        case let .proof(proof):
            try fields.encode("proof", forKey: .type)
            try fields.encode(proof, forKey: .proof)
        case let .consent(isGiven):
            try fields.encode("consent", forKey: .type)
            try fields.encode(isGiven, forKey: .isGiven)
        case let .did(id, outcome):
            try fields.encode(id, forKey: .id)
            try fields.encode(outcome.isDone, forKey: .isDone)
            try write("did", outcome.text)
        case let .settings(settings):
            try fields.encode("settings", forKey: .type)
            try fields.encode(settings, forKey: .settings)
        case let .stop(id):
            try fields.encode("stop", forKey: .type)
            try fields.encode(id, forKey: .id)
        case let .unplan(id):
            try fields.encode("unplan", forKey: .type)
            try fields.encode(id, forKey: .id)
        case let .brain(wish):
            try fields.encode("brain", forKey: .type)
            try fields.encode(wish, forKey: .wish)
        case let .memory(correction):
            try fields.encode("memory", forKey: .type)
            try fields.encode(correction, forKey: .correction)
        case let .place(address):
            try fields.encode("place", forKey: .type)
            try fields.encode(address, forKey: .address)
        case .listening: try fields.encode("listening", forKey: .type)
        case .stepAside: try fields.encode("step_aside", forKey: .type)
        case .ping: try fields.encode("ping", forKey: .type)
        case let .task(errand):
            try fields.encode(errand.id.uuidString, forKey: .id)
            try write("task", errand.text)
        case let .hearing(text): try write("hearing", text)
        case let .note(text): try write("note", text)
        }
    }
}

/// One thing to do. The Mac does it once, however often it is told, so it can be told again after a broken connection.
struct Errand: Equatable {
    let id = UUID()
    let text: String
}

/// Work for later, as the Mac keeps it.
struct Plan: Codable, Identifiable, Equatable, Sendable {
    let id: Int
    let when: String
    let task: String
}

struct FromMac: Decodable {
    enum Kind: String, Decodable {
        case hello, ready, pong, known, working, look, ask, order, done, answer, failed, report, plans, memory, brains, notices, job, bell, funnel, introduction, bridge
        #if DEBUG
        case rehearse
        #endif
    }
    let type: Kind
    let text: String?
    /// The errand this is about.
    let task: String?
    let nonce: String?
    let proof: String?
    /// What a report is about: something that was planned.
    let request: String?
    let hasWorked: Bool?
    let plans: [Plan]?
    let notices: [String]?
    let question: String?
    let place: String?
    let content: String?
    let yes: String?
    /// The number of an order.
    let id: String?
    let order: WireOrder?
    /// Everything that is remembered.
    let rows: [Remembered]?
    /// People, places and apps the owner speaks of.
    let names: [String]?
    let forgotten: Forgotten?
    /// Who thinks, and who else could.
    let used: Brains.Choice?
    let providers: [Brains.Row]?
    let job: Job?
    /// Where the Mac hears this app ring and call when it has let go of the phone or is not let in.
    let address: String?
    /// Public WSS address over Tailscale Funnel (`wss://<host>:8443/ws`), used when `FreefallRoute` switches Tailscale VPN off.
    let url: String?
    /// Base64 RemotePairing record for this phone's own loopback tunnel (`Introduction`).
    let record: String?
    /// What to do in a test, as a link to this app.
    let link: String?

    var inquiry: Inquiry? {
        guard let question, let place, let content, let yes else { return nil }
        return Inquiry(question: question, place: place, content: content, yes: yes)
    }

    private enum CodingKeys: String, CodingKey {
        case type, text, task, nonce, proof, request, plans, notices, question, place, content, yes, id, order, rows, names, forgotten, used, providers, job, address, url, record, link
        case hasWorked = "has_worked"
    }
}

/// The Mac's way in:
/// 1. Direct encrypted tunnel (`fd..`:47811) over USB or Wi-Fi.
/// 2. Direct Tailscale TCP (`100.x.x.x:47812`) when Tailscale VPN is active.
/// 3. Tailscale Funnel WebSocket (`wss://<host>:8443/ws`) when `FreefallRoute` split-tunnel VPN is active (Tailscale VPN off).
/// All three require the exact same HMAC-SHA256 mutual challenge-response with the 32-byte shared Keychain key.
@MainActor
final class Link {
    private static let port: NWEndpoint.Port = 47811
    /// Where the Mac takes calls over Tailscale (`mac/src/bell.rs`).
    private static let callPort: NWEndpoint.Port = 47812
    /// Rings at the Mac when the door is open. iOS passes it on at once, so that nobody has to keep asking.
    private static let bell = "dev.freefall.app.awake"
    private static let timeToAnswer = Duration.milliseconds(700)
    /// While an app sleeps, iOS takes its door away and lets it go on saying that it is open. So it is not believed for longer
    /// than a Mac far away needs to come in.
    private static let timeToBelieve = Duration.seconds(3)
    private static let addressKey = "macAddress"
    private static let funnelKey = "macFunnelURL"
    private static let mostStrangers = 4

    var onMessage: (FromMac) -> Void = { _ in }
    /// Called when the Mac asks the phone's local Rust engine to execute a `BridgeOp` (`(id, rawOpJSON)`).
    var onBridge: (UInt64, String) -> Void = { _, _ in }
    /// Called whenever a Mac has come in and when it has gone.
    var onChange: (Bool) -> Void = { _ in }

    private var key = Key.load()
    private var listener: NWListener?
    private var opened = ContinuousClock.now
    /// Whoever proved to know the key last.
    private var mac: (any LineCaller)?
    /// Have not proved anything yet and cannot push the Mac out.
    private var strangers: [any LineCaller] = []
    /// The Mac this app has called itself (over Tailscale TCP or Funnel WSS), whether it has answered or not.
    private var called: (any LineCaller)?
    private var check: Task<Void, Never>?
    /// Notes from before the Mac was there.
    private var unsaid: [ToMac] = []

    var isPaired: Bool { key != nil }
    var isConnected: Bool { mac != nil }
    /// The Mac is on the line via call/WebSocket rather than the iOS USB/Wi-Fi tunnel.
    var isCall: Bool { mac != nil && mac === called }

    func isPaired(with other: Key) -> Bool { key == other }

    /// Call whenever the app comes to life, and now and then for as long as no Mac is there: iOS closes the door of an app that
    /// slept, and a network can go without a word.
    func open() {
        if let mac { return ask(mac) }
        if let listener, case .ready = listener.state, ContinuousClock.now - opened < Self.timeToBelieve { return ring() }
        listener?.stateUpdateHandler = nil
        listener?.cancel()
        let parameters = NWParameters.tcp
        parameters.allowLocalEndpointReuse = true
        guard let listener = try? NWListener(using: parameters, on: Self.port) else { return }
        listener.newConnectionHandler = { [weak self] connection in
            MainActor.assumeIsolated { self?.accept(connection) }
        }
        listener.stateUpdateHandler = { [weak self] state in
            MainActor.assumeIsolated { if case .ready = state { self?.ring() } }
        }
        listener.start(queue: .main)
        self.listener = listener
        opened = .now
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
        mac?.hangUp()
        ring()
    }

    func send(_ message: ToMac) {
        if let mac { return mac.send(message) }
        if case .note = message { unsaid = Array(unsaid.suffix(9)) + [message] }
    }

    /// Announces whether local screen control (`FreefallRoute`) is active, along with the installed apps array JSON.
    func sendLocal(ready: Bool, appsJSON: Data?) {
        guard let mac else { return }
        let apps = appsJSON.flatMap { String(data: $0, encoding: .utf8) } ?? "[]"
        let raw = "{\"type\":\"local\",\"ready\":\(ready ? "true" : "false"),\"apps\":\(apps)}"
        mac.sendRaw(raw)
    }

    /// Returns a raw `BridgeReply` JSON for `ToApp::Bridge { id, op }`.
    func sendBridgeResult(id: UInt64, replyJSON: String) {
        guard let mac else { return }
        mac.sendRaw("{\"type\":\"bridge_result\",\"id\":\(id),\"reply\":\(replyJSON)}")
    }

    /// A Mac that is connected to the phone hears the last, one that lets it sleep only the first two.
    private func ring() {
        if let address = UserDefaults.standard.string(forKey: Self.addressKey) {
            PrivateNetwork.ring(at: address)
        }
        callMac()
        CFNotificationCenterPostNotification(CFNotificationCenterGetDarwinNotifyCenter(), CFNotificationName(Self.bell as CFString), nil, nil, true)
    }

    /// Calls the Mac over Tailscale TCP if Tailscale VPN is active; otherwise calls over Tailscale Funnel WSS (so Freefall works
    /// even while `FreefallRoute` split-tunnel VPN has switched Tailscale VPN off).
    private func callMac() {
        guard called == nil, isPaired else { return }
        if PrivateNetwork.address != nil, let address = UserDefaults.standard.string(forKey: Self.addressKey) {
            called = begin(TcpCaller(NWConnection(host: NWEndpoint.Host(address), port: Self.callPort, using: .tcp)))
        } else if let funnel = UserDefaults.standard.string(forKey: Self.funnelKey), let url = URL(string: funnel) {
            called = begin(WebSocketCaller(url: url))
        }
    }

    /// A Mac that does not answer has gone; another one, or the same one again, may come in its place.
    private func ask(_ mac: any LineCaller) {
        guard check == nil else { return }
        mac.send(.ping)
        check = Task {
            try? await Task.sleep(for: Self.timeToAnswer)
            guard !Task.isCancelled else { return }
            check = nil
            mac.hangUp()
            open()
        }
    }

    private func accept(_ connection: NWConnection) {
        guard Self.isTunnel(connection.endpoint) else { return connection.cancel() }
        if strangers.count >= Self.mostStrangers { strangers.removeFirst().hangUp() }
        strangers.append(begin(TcpCaller(connection)))
    }

    /// Whoever called whom, this app says the first word.
    private func begin(_ caller: any LineCaller) -> any LineCaller {
        caller.onLine = { [weak self, weak caller] in if let caller { self?.take($0, from: caller) } }
        caller.onEnd = { [weak self, weak caller] in if let caller { self?.leave(caller) } }
        caller.start(greeting: .hello(nonce: caller.nonce, isPaired: isPaired, hasIntroduction: Introduction.load() != nil))
        return caller
    }

    private static func isTunnel(_ endpoint: NWEndpoint) -> Bool {
        guard case let .hostPort(.ipv6(address), _) = endpoint else { return false }
        // every app on this phone can come from its address in the owner's private network, which begins with fd as well
        return address.rawValue.first == 0xFD && !address.rawValue.starts(with: [0xFD, 0x7A, 0x11, 0x5C, 0xA1, 0xE0])
    }

    private func take(_ line: Data, from caller: any LineCaller) {
        // Fast path for `bridge` RPC lines: pass raw `"op"` JSON directly to Rust without Swift re-decoding.
        if caller === mac,
           let obj = try? JSONSerialization.jsonObject(with: line) as? [String: Any],
           obj["type"] as? String == "bridge",
           let idNum = obj["id"] as? NSNumber,
           let opObj = obj["op"],
           let opData = try? JSONSerialization.data(withJSONObject: opObj),
           let opJSON = String(data: opData, encoding: .utf8)
        {
            check?.cancel()
            check = nil
            onBridge(idNum.uint64Value, opJSON)
            return
        }
        guard let message = try? JSONDecoder().decode(FromMac.self, from: line) else { return }
        guard caller === mac else { return greet(message, from: caller) }
        check?.cancel()
        check = nil
        switch message.type {
        case .pong, .bridge: break
        case .bell: UserDefaults.standard.set(message.address, forKey: Self.addressKey)
        case .funnel:
            if let url = message.url { UserDefaults.standard.set(url, forKey: Self.funnelKey) }
        case .introduction:
            if let b64 = message.record, let data = Data(base64Encoded: b64) { Introduction.keep(data) }
        default: onMessage(message)
        }
    }

    /// Nothing is said or believed before the other side has proved itself. In a call both have names of their own (`mac/src/companion.rs`),
    /// so that nobody can pass on here what the Mac says there.
    private func greet(_ message: FromMac, from caller: any LineCaller) {
        let (macSide, ownSide) = caller === called ? ("mac-call", "app-call") : ("mac", "app")
        guard let key, message.type == .hello, let theirs = message.nonce, let proof = message.proof, key.accepts(proof, of: macSide, for: caller.nonce) else {
            return caller.hangUp()
        }
        caller.send(.proof(key.proof(of: ownSide, for: theirs)))
        strangers.removeAll { $0 === caller }
        let last = mac
        mac = caller
        last?.hangUp()
        onChange(true)
        unsaid.forEach(caller.send)
        unsaid = []
    }

    private func leave(_ caller: any LineCaller) {
        strangers.removeAll { $0 === caller }
        let wasTailscaleCall = caller === called && caller is TcpCaller
        if caller === called { called = nil }
        guard caller === mac else {
            // If Tailscale TCP call failed before authenticating, try Funnel WSS immediately.
            if wasTailscaleCall, mac == nil, let funnel = UserDefaults.standard.string(forKey: Self.funnelKey), let url = URL(string: funnel) {
                called = begin(WebSocketCaller(url: url))
            }
            return
        }
        mac = nil
        check?.cancel()
        check = nil
        onChange(false)
        // if this app still runs, it was only the connection that broke
        open()
    }
}

@MainActor
private protocol LineCaller: AnyObject {
    var nonce: String { get }
    var onLine: (Data) -> Void { get set }
    var onEnd: () -> Void { get set }
    func start(greeting: ToMac)
    func send(_ message: ToMac)
    func sendRaw(_ jsonLine: String)
    func hangUp()
}

/// One TCP connection, with a JSON object per line in both directions.
@MainActor
private final class TcpCaller: LineCaller {
    let nonce = Key.nonce()
    var onLine: (Data) -> Void = { _ in }
    var onEnd: () -> Void = {}

    private let connection: NWConnection
    private var received = Data()

    init(_ connection: NWConnection) { self.connection = connection }

    func start(greeting: ToMac) {
        connection.stateUpdateHandler = { [weak self] state in
            MainActor.assumeIsolated {
                switch state {
                case .ready: self?.send(greeting)
                case .waiting: self?.hangUp()
                case .failed, .cancelled: self?.onEnd()
                default: break
                }
            }
        }
        connection.start(queue: .main)
        receive()
    }

    func send(_ message: ToMac) {
        guard var line = try? JSONEncoder().encode(message) else { return }
        line.append(0x0A)
        connection.send(content: line, completion: .contentProcessed { _ in })
    }

    func sendRaw(_ jsonLine: String) {
        var data = Data(jsonLine.utf8)
        data.append(0x0A)
        connection.send(content: data, completion: .contentProcessed { _ in })
    }

    func hangUp() { connection.cancel() }

    private func receive() {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 65_536) { [weak self] data, _, isOver, error in
            MainActor.assumeIsolated {
                guard let self else { return }
                if let data { self.split(data) }
                if isOver || error != nil { self.hangUp() } else { self.receive() }
            }
        }
    }

    private func split(_ data: Data) {
        var rest = data[...]
        while let end = rest.range(of: Data([0x0A]))?.lowerBound {
            let line = received + rest[..<end]
            received = Data()
            rest = rest[rest.index(after: end)...]
            onLine(line)
        }
        received.append(rest)
    }
}

/// One WebSocket connection over TLS (Tailscale Funnel), carrying one JSON object per text frame.
@MainActor
private final class WebSocketCaller: LineCaller {
    let nonce = Key.nonce()
    var onLine: (Data) -> Void = { _ in }
    var onEnd: () -> Void = {}

    private let task: URLSessionWebSocketTask
    private var ended = false

    init(url: URL) {
        self.task = URLSession.shared.webSocketTask(with: url)
    }

    func start(greeting: ToMac) {
        task.resume()
        receive()
        send(greeting)
    }

    func send(_ message: ToMac) {
        guard let data = try? JSONEncoder().encode(message), let text = String(data: data, encoding: .utf8) else { return }
        sendRaw(text)
    }

    func sendRaw(_ jsonLine: String) {
        guard !ended else { return }
        task.send(.string(jsonLine)) { [weak self] error in
            if error != nil {
                Task { @MainActor in self?.finish() }
            }
        }
    }

    func hangUp() {
        finish()
    }

    private func receive() {
        task.receive { [weak self] result in
            Task { @MainActor [weak self] in
                guard let self, !self.ended else { return }
                switch result {
                case let .success(.string(text)):
                    self.onLine(Data(text.utf8))
                    self.receive()
                case let .success(.data(data)):
                    self.onLine(data)
                    self.receive()
                case .success:
                    self.receive()
                case .failure:
                    self.finish()
                }
            }
        }
    }

    private func finish() {
        guard !ended else { return }
        ended = true
        task.cancel(with: .normalClosure, reason: nil)
        onEnd()
    }
}
