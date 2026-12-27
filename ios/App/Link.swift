import CryptoKit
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
    /// `to` is the `Inquiry.id` of the question that stood above the button.
    case consent(Bool, to: String)
    /// This app has answered the owner by itself.
    case answered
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
    /// This phone's address in a private network, and where iOS last let its own tunnel in.
    case place(String, port: UInt16?)
    /// A button brought the app to the front, where it has nothing to show. The Mac knows which app was there before.
    case stepAside
    /// Something for whoever looks after Freefall, never what the owner said.
    case note(String)
    case ping

    private enum Key: String, CodingKey {
        case type, text, nonce, proof, id, settings, correction, wish, address, port, orders
        case isPaired = "is_paired"
        case hasIntroduction = "has_introduction"
        case isGiven = "is_given", about
        case isCalled = "is_called"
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
        case .answered: try fields.encode("answered", forKey: .type)
        case let .consent(isGiven, question):
            try fields.encode("consent", forKey: .type)
            try fields.encode(question, forKey: .about)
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
        case let .place(address, port):
            try fields.encode("place", forKey: .type)
            try fields.encode(address, forKey: .address)
            try fields.encodeIfPresent(port, forKey: .port)
        case .listening: try fields.encode("listening", forKey: .type)
        case .stepAside: try fields.encode("step_aside", forKey: .type)
        case .ping: try fields.encode("ping", forKey: .type)
        case let .task(errand):
            try fields.encode(errand.id.uuidString, forKey: .id)
            try fields.encode(errand.isCalled, forKey: .isCalled)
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
    /// Whether he called for it, or just went on speaking after an answer.
    let isCalled: Bool
}

/// Work for later, as the Mac keeps it.
struct Plan: Codable, Identifiable, Equatable, Sendable {
    let id: Int
    let when: String
    let task: String
}

struct FromMac: Decodable {
    /// More than a thought: a step on the phone, or a question to the owner before one.
    var isWork: Bool {
        switch type {
        case .working: doing != .thinking
        case .look, .ask, .order: true
        default: false
        }
    }

    enum Kind: String, Decodable {
        case hello, ready, pong, known, working, look, ask, order, done, answer, failed, report, plans, memory, brains, notices, job, bell, introduction
        #if DEBUG
        case rehearse
        #endif
    }
    let type: Kind
    let text: String?
    /// What is being done just now, for its sign.
    let doing: Doing?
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
    /// What this phone lets the Mac in with, for its own tunnel.
    let record: Data?
    /// What to do in a test, as a link to this app.
    let link: String?

    var inquiry: Inquiry? {
        guard let question, let place, let content, let yes else { return nil }
        return Inquiry(question: question, place: place, content: content, yes: yes, no: Inquiry.goBack)
    }

    private enum CodingKeys: String, CodingKey {
        case type, text, doing, task, nonce, proof, request, plans, notices, question, place, content, yes, id, order, rows, names, forgotten, used, providers, job, address, record, link
        case hasWorked = "has_worked"
    }
}

/// The Mac's way in. A paired Mac comes through the encrypted tunnel iOS opens for it, whose addresses begin with fd;
/// everybody else is turned away at the door, and even the Mac has to prove that it knows the key.
///
/// iOS opens that tunnel only while the phone is on some Wi-Fi. So the app also calls the Mac through the owner's private network. Over
/// such a call the Mac thinks and has this app do things, but cannot touch the screen, and it takes the call only if there is no
/// tunnel.
@MainActor
final class Link {
    private static let port: NWEndpoint.Port = 47811
    /// Where the Mac takes calls (`mac/src/bell.rs`).
    private static let callPort: NWEndpoint.Port = 47812
    /// Rings at the Mac when the door is open. iOS passes it on at once, so that nobody has to keep asking.
    private static let bell = "dev.freefall.app.awake"
    private static let timeToAnswer = Duration.milliseconds(700)
    /// While an app sleeps, iOS takes its door away and lets it go on saying that it is open. So it is not believed for longer
    /// than a Mac far away needs to come in.
    private static let timeToBelieve = Duration.seconds(3)
    private static let secondsToPickUp = 5
    private static let addressKey = "macAddress"
    private static let mostStrangers = 4
    /// As many as the tunnel keeps (`ios/Route/Diary.swift`).
    private static let mostUnsaid = 80

    var onMessage: (FromMac) -> Void = { _ in }
    /// The Mac wants something done on the phone itself: a number, and what, as it wrote it. Passed on unread.
    var onWork: (Int, String) -> Void = { _, _ in }
    /// What this phone lets the Mac in with, for the tunnel of this app.
    var onIntroduction: (Data) -> Void = { _ in }
    /// Whether the tunnel of this app can go in by itself, so that the Mac need not tell it again how.
    var isIntroduced = false
    /// Called whenever a Mac has come in and when it has gone.
    var onChange: (Bool) -> Void = { _ in }

    private var storedKey = Key.read()
    private var key: Key? { storedKey.key }
    var pairing: MacPairing { storedKey.pairing }
    /// Whether this Mac was told the apps on this connection, so a broken line is told again on the next one. It keeps them on its disk, and the list is some 25 KB.
    private(set) var hasToldApps = false
    private var listener: NWListener?
    private var opened = ContinuousClock.now
    /// Whoever proved to know the key last.
    private var mac: Caller?
    /// Have not proved anything yet and cannot push the Mac out.
    private var strangers: [Caller] = []
    /// The Mac this app has called itself, whether it has answered or not.
    private var called: Caller?
    private var check: Task<Void, Never>?
    /// Notes from before the Mac was there.
    private var unsaid: [ToMac] = []

    var isPaired: Bool { key != nil }
    var isConnected: Bool { mac != nil }
    /// The Mac is on the line, but not in the phone.
    var isCall: Bool { mac != nil && mac === called }

    /// Call now and then while the Mac does something: one that has gone to sleep says nothing, and iOS notices after 45 s. It answers while
    /// it works, too, but on a slow network not at once.
    func seeWhetherItIsThere() {
        if let mac { ask(mac, patience: Self.timeToBelieve) }
    }

    /// Call whenever the app comes to life, and now and then for as long as no Mac is there: iOS closes the door of an app that
    /// slept, and a network can go without a word.
    func open() {
        if let mac { return ask(mac, patience: Self.timeToAnswer) }
        if let listener, case .ready = listener.state, ContinuousClock.now - opened < Self.timeToBelieve { return ring() }
        listener?.stateUpdateHandler = nil
        listener?.cancel()
        let parameters = NWParameters(tls: nil, tcp: Self.lasting())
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

    func isPaired(with other: Key) -> Bool { key == other }

    func replace(with new: Key) {
        guard new.save() else { return }
        storedKey = (new, .paired)
        hasToldApps = false
        mac?.hangUp()
        ring()
    }

    func send(_ message: ToMac) {
        if let mac { return mac.send(message) }
        if case .note = message { unsaid = Array(unsaid.suffix(Self.mostUnsaid - 1)) + [message] }
    }

    /// Where the Mac is called. An app that was deleted has forgotten it, and is told by a link from the Mac's own page.
    func believe(_ address: String, _ proof: String) {
        guard let key, key.accepts(proof, of: "bell", for: address), PrivateNetwork.reaches(address) else { return }
        UserDefaults.standard.set(address, forKey: Self.addressKey)
    }

    /// Whether the phone can be read and pressed by its own tunnel now, and once what apps it has, as the engine wrote them.
    func tell(isReady: Bool, isOutside: Bool, apps: String?) {
        if mac != nil, apps != nil { hasToldApps = true }
        mac?.send(line: #"{"type":"local","ready":\#(isReady),"is_outside":\#(isOutside),"apps":\#(apps ?? "[]")}"#)
    }

    func answer(_ id: Int, with reply: String) { mac?.send(line: #"{"type":"bridge_result","id":\#(id),"reply":\#(reply)}"#) }

    /// `{"type":"bridge","id":7,"op":{…}}`. What is asked may be long and is the engine's business, so only its beginning is looked at.
    static func work(in line: Data) -> (Int, String)? {
        let text = String(decoding: line, as: UTF8.self)
        guard let head = text.prefixMatch(of: /\{"type":"bridge","id":(\d+),"op":/), let id = Int(head.1), text.hasSuffix("}") else { return nil }
        return (id, String(text[head.range.upperBound...].dropLast()))
    }

    /// A Mac that is connected to the phone hears the last, one that lets it sleep only the first two.
    private func ring() {
        if let address = UserDefaults.standard.string(forKey: Self.addressKey) {
            PrivateNetwork.ring(at: address)
            call(address)
        }
        CFNotificationCenterPostNotification(CFNotificationCenterGetDarwinNotifyCenter(), CFNotificationName(Self.bell as CFString), nil, nil, true)
    }

    /// Without the private network the address may be somebody else's, who could not prove anything, but need not be asked either.
    private func call(_ address: String) {
        guard called == nil, isPaired, PrivateNetwork.address != nil else { return }
        let tcp = Self.lasting()
        // iOS would go on for more than a minute, and nobody else is called meanwhile
        tcp.connectionTimeout = Self.secondsToPickUp
        called = begin(NWConnection(host: NWEndpoint.Host(address), port: Self.callPort, using: NWParameters(tls: nil, tcp: tcp)))
    }

    /// A line that has died says nothing, and the Mac's end notices alone; not sooner than that one, or a short outage would cost it.
    private static func lasting() -> NWProtocolTCP.Options {
        let tcp = NWProtocolTCP.Options()
        (tcp.enableKeepalive, tcp.keepaliveIdle, tcp.keepaliveInterval, tcp.keepaliveCount, tcp.noDelay) = (true, 20, 5, 5, true)
        return tcp
    }

    /// A Mac that does not answer has gone; another one, or the same one again, may come in its place.
    private func ask(_ mac: Caller, patience: Duration) {
        guard check == nil else { return }
        mac.send(.ping)
        check = Task {
            try? await Task.sleep(for: patience)
            guard !Task.isCancelled else { return }
            check = nil
            mac.hangUp()
            open()
        }
    }

    private func accept(_ connection: NWConnection) {
        guard Self.isTunnel(connection.endpoint) else { return connection.cancel() }
        // Whoever came while this app slept was let in by iOS and may be gone since, without anybody saying so. Four of them kept the
        // door shut for ninety seconds (2026-12-25), so the one that waits the longest makes room.
        if strangers.count >= Self.mostStrangers { strangers.removeFirst().hangUp() }
        strangers.append(begin(connection))
    }

    /// Whoever called whom, this app says the first word.
    private func begin(_ connection: NWConnection) -> Caller {
        let caller = Caller(connection)
        caller.onLine = { [weak self, weak caller] in if let caller { self?.take($0, from: caller) } }
        caller.onEnd = { [weak self, weak caller] in if let caller { self?.leave(caller) } }
        caller.start(greeting: .hello(nonce: caller.nonce, isPaired: isPaired, hasIntroduction: isIntroduced))
        return caller
    }

    private static func isTunnel(_ endpoint: NWEndpoint) -> Bool {
        guard case let .hostPort(.ipv6(address), _) = endpoint else { return false }
        // every app on this phone can come from its address in the owner's private network, which begins with fd as well
        return address.rawValue.first == 0xFD && !address.rawValue.starts(with: [0xFD, 0x7A, 0x11, 0x5C, 0xA1, 0xE0])
    }

    private static func place(of error: any Error) -> String {
        let path: [any CodingKey] = switch error {
        case let DecodingError.keyNotFound(key, context): context.codingPath + [key]
        case let DecodingError.typeMismatch(_, context), let DecodingError.valueNotFound(_, context), let DecodingError.dataCorrupted(context): context.codingPath
        default: []
        }
        return path.map(\.stringValue).joined(separator: ".")
    }

    private func take(_ line: Data, from caller: Caller) {
        // only a Mac that this app has called itself wants anything done by it; one that is in the phone does that alone
        if caller === mac, caller === called, let (id, op) = Self.work(in: line) { return onWork(id, op) }
        let message: FromMac
        do { message = try JSONDecoder().decode(FromMac.self, from: line) } catch {
            // where it could not be read, never what stood there
            if caller === mac { send(.note("cannot read what the Mac says: \(Self.place(of: error))")) }
            return
        }
        guard caller === mac else { return greet(message, from: caller) }
        check?.cancel()
        check = nil
        switch message.type {
        case .pong: break
        // believed only of whoever knows the key, because he hears every call from then on
        case .bell:
            if let address = message.address, let proof = message.proof { believe(address, proof) }
        case .introduction: if let locked = message.record, let record = caller.open(locked) { onIntroduction(record) }
        default: onMessage(message)
        }
    }

    /// Nothing is said or believed before the other side has proved itself. In a call both have names of their own (`mac/src/companion.rs`),
    /// so that nobody can pass on here what the Mac says there.
    private func greet(_ message: FromMac, from caller: Caller) {
        let (macSide, ownSide) = caller === called ? ("mac-call", "app-call") : ("mac", "app")
        guard let key, message.type == .hello, let theirs = message.nonce, let proof = message.proof, key.accepts(proof, of: macSide, for: caller.nonce) else {
            return caller.hangUp()
        }
        caller.seal = key.seal(for: "introduction", caller.nonce, theirs)
        caller.send(.proof(key.proof(of: ownSide, for: theirs)))
        strangers.removeAll { $0 === caller }
        let last = mac
        mac = caller
        hasToldApps = false
        last?.hangUp()
        onChange(true)
        unsaid.forEach(caller.send)
        unsaid = []
    }

    private func leave(_ caller: Caller) {
        strangers.removeAll { $0 === caller }
        if caller === called { called = nil }
        guard caller === mac else { return }
        mac = nil
        check?.cancel()
        check = nil
        onChange(false)
        // if this app still runs, it was only the connection that broke
        open()
    }
}

/// One connection, with a JSON object per line in both directions.
@MainActor
private final class Caller {
    /// What the other side has to prove itself with.
    let nonce = Key.nonce()
    /// Known to nobody who only passes on what the two sides say (`mac/src/companion.rs`).
    var seal: SymmetricKey?
    var onLine: (Data) -> Void = { _ in }
    var onEnd: () -> Void = {}

    private let connection: NWConnection
    /// The line that has not ended yet.
    private var received = Data()

    init(_ connection: NWConnection) { self.connection = connection }

    func start(greeting: ToMac) {
        connection.stateUpdateHandler = { [weak self] state in
            MainActor.assumeIsolated {
                switch state {
                case .ready: self?.send(greeting)
                // nobody answers there now; the next ring calls again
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

    /// What the Mac has locked for this line.
    func open(_ locked: Data) -> Data? {
        guard let seal, let box = try? ChaChaPoly.SealedBox(combined: locked) else { return nil }
        return try? ChaChaPoly.open(box, using: seal)
    }

    /// One that is written already.
    func send(line: String) { connection.send(content: Data(line.utf8) + [0x0A], completion: .contentProcessed { _ in }) }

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

    /// Only what has just come is searched for the end of a line. A long one comes in many pieces, and looking through all of
    /// it after each of them held up the screen.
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
