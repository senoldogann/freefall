import CryptoKit
import Foundation
import Looks
import Network
import Reflex

enum ToMac: Encodable {
    struct Outcome: Equatable, Codable {
        let isDone: Bool
        let text: String
        /// The list of what was done could not be read, so an earlier sending of the same number may have been carried out.
        var priorUnknown: Bool? = nil
    }

    /// What was said and heard without a Mac. `hasChanged`: something was set, written or deleted.
    struct ByItself: Equatable {
        let words: String
        let answer: String
        let at: Date
        let hasChanged: Bool
    }

    case hello(nonce: String, isPaired: Bool, hasIntroduction: Bool)
    case proof(String)
    /// The owner may speak now, about whatever he looks at.
    case listening
    /// What has been understood so far, so that the Mac can get ready before the sentence ends.
    /// `isCalled`: as in `Errand`. Of what he has not called for nothing is begun before it is judged.
    case hearing(String, byPhrase: Bool, isCalled: Bool)
    case task(Errand)
    /// `to` is the `Inquiry.id` of the question that stood above the button, and `of` the request that has asked it. `words`: what he said instead of yes or no.
    case consent(Bool, to: String, of: String?, words: String?)
    /// He says something to the request with this number, which is under way.
    case say(String, String)
    /// This app has answered the owner by itself. His next words may be about it.
    case answered(ByItself)
    /// What came of the order with this number: what to tell the owner, or why it did not work.
    case did(String, Outcome)
    case settings(WireSettings)
    /// The task or job with this number.
    case stop(String)
    /// The jobs of the Mac that this app has before it. One that has ended while nobody was on the line gets its end then.
    case keeps([String])
    case plan(PlanChange)
    /// He has arrived at a place or left it, so many seconds ago.
    case reached(Watched, ago: UInt32)
    /// What the owner does about something that is remembered.
    case memory(Correction)
    /// What the owner does on the page "Beyin".
    case brain(Brains.Wish)
    /// This phone's address in a private network, and where iOS last let its own tunnel in.
    case place(String, port: UInt16?)
    /// A button brought the app to the front, where it has nothing to show. The Mac knows which app was there before.
    case stepAside
    /// Name the moments of a request that is done. Only a Mac that has said `FromMac.Kind.recounts` is asked.
    case recount(Trail.Recount)
    /// Something for whoever looks after Freefall, never what the owner said.
    case note(String)
    case ping

    private enum Key: String, CodingKey {
        case type, text, nonce, proof, id, settings, correction, wish, address, port, orders, words, answer, chat, before, jobs, attachment
        case showsVisitors = "shows_visitors"
        case secureVersion = "secure_version"
        case isPaired = "is_paired"
        case hasIntroduction = "has_introduction"
        case takesAlong = "takes_along"
        case isGiven = "is_given", about
        case isCalled = "is_called"
        case byPhrase = "by_phrase"
        case isDone = "is_done"
        case hasChanged = "has_changed"
        case place, edge, ago
        case said, told, steps
        case showsSteps = "shows_steps"
        case showsChats = "shows_chats"
        case keepsJobs = "keeps_jobs"
        case waited = "waited_ms"
        case priorUnknown = "prior_unknown"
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
            try fields.encode(CompanionProof.version, forKey: .secureVersion)
            try fields.encode(isPaired, forKey: .isPaired)
            try fields.encode(hasIntroduction, forKey: .hasIntroduction)
            // one from before it would be waited for in vain
            try fields.encode(true, forKey: .takesAlong)
            // one that does not say so is never asked to
            try fields.encode(true, forKey: .showsVisitors)
            // a Mac tells only such an app that it names the moments of a request
            try fields.encode(true, forKey: .showsSteps)
            // one from before there were chats is sent neither pictures nor what is being written
            try fields.encode(true, forKey: .showsChats)
            // one from before it knows a job only by its request, and would throw away what it is told of any other
            try fields.encode(true, forKey: .keepsJobs)
            // the Mac may be newer than this app
            try fields.encode(WireOrder.kinds, forKey: .orders)
        case let .proof(proof):
            try fields.encode("proof", forKey: .type)
            try fields.encode(proof, forKey: .proof)
        case let .answered(done):
            try fields.encode("answered", forKey: .type)
            try fields.encode(done.hasChanged, forKey: .hasChanged)
            try fields.encode(done.words, forKey: .words)
            try fields.encode(done.answer, forKey: .answer)
            // it may have waited for the Mac
            try fields.encode(Int(max(0, Date.now.timeIntervalSince(done.at))), forKey: .ago)
        case let .consent(isGiven, question, request, words):
            try fields.encode("consent", forKey: .type)
            try fields.encode(question, forKey: .about)
            try fields.encode(isGiven, forKey: .isGiven)
            try fields.encodeIfPresent(words, forKey: .words)
            try fields.encodeIfPresent(request, forKey: .id)
        case let .say(request, words):
            try fields.encode(request, forKey: .id)
            try write("say", words)
        case let .did(id, outcome):
            try fields.encode(id, forKey: .id)
            try fields.encode(outcome.isDone, forKey: .isDone)
            try fields.encodeIfPresent(outcome.priorUnknown, forKey: .priorUnknown)
            try write("did", outcome.text)
        case let .settings(settings):
            try fields.encode("settings", forKey: .type)
            try fields.encode(settings, forKey: .settings)
        case let .stop(id):
            try fields.encode("stop", forKey: .type)
            try fields.encode(id, forKey: .id)
        case let .keeps(jobs):
            try fields.encode("keeps", forKey: .type)
            try fields.encode(jobs, forKey: .jobs)
        case let .plan(change): try change.encode(to: encoder)
        case let .reached(crossed, ago):
            try fields.encode("reached", forKey: .type)
            try fields.encode(crossed.place, forKey: .place)
            try fields.encode(crossed.edge, forKey: .edge)
            try fields.encode(ago, forKey: .ago)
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
        case let .recount(recount):
            try fields.encode("recount", forKey: .type)
            try fields.encode(recount.id, forKey: .id)
            try fields.encode(recount.said, forKey: .said)
            try fields.encode(recount.told, forKey: .told)
            try fields.encode(recount.steps, forKey: .steps)
        case .listening: try fields.encode("listening", forKey: .type)
        case .stepAside: try fields.encode("step_aside", forKey: .type)
        case .ping: try fields.encode("ping", forKey: .type)
        case let .task(errand):
            try fields.encode(errand.id.uuidString, forKey: .id)
            try fields.encode(errand.isCalled, forKey: .isCalled)
            try fields.encode(errand.byPhrase, forKey: .byPhrase)
            try fields.encodeIfPresent(errand.chat?.uuidString, forKey: .chat)
            try fields.encode(errand.before, forKey: .before)
            try fields.encode(errand.waited, forKey: .waited)
            try fields.encodeIfPresent(errand.attachment, forKey: .attachment)
            try write("task", errand.text)
        case let .hearing(text, byPhrase, isCalled):
            try fields.encode(byPhrase, forKey: .byPhrase)
            try fields.encode(isCalled, forKey: .isCalled)
            try write("hearing", text)
        case let .note(text): try write("note", text)
        }
    }

    /// Whether it is no longer than a line may be. A longer one would end the line.
    var fitsIntoLine: Bool { (try? JSONEncoder().encode(self)).map { $0.count <= SecureRecords.maximum } ?? false }
}

/// One thing to do. The Mac does it once, however often it is told, so it can be told again after a broken connection.
struct Errand: Equatable {
    /// What the owner answers to the card of a job that rests.
    struct Given: Equatable, Encodable {
        let about: String
        let is_given: Bool
        /// What he said instead. It agrees to nothing.
        let words: String?
    }

    /// Whoever goes on with a job has its number.
    let id: UUID
    /// He may have more to say before anybody begins with it.
    var text: String
    /// The chat it belongs to, and what was said and heard in that before.
    var chat: ChatSummary.ID?
    var before: [Here.Before] = []
    /// Whether he called for it, or just went on speaking after an answer.
    let isCalled: Bool
    /// Whether he called with a phrase. iOS hears it in other talk, too, so whoever thinks looks first whether this was meant for us.
    let byPhrase: Bool
    /// The plan of this phone that he has started.
    let plan: KeptPlans.Start?
    let answer: Given?
    var attachment: Attachment?
    private let said = ContinuousClock.now

    /// So many milliseconds ago he said it. A page that is kept for him goes only for something that he has said since.
    var waited: Int { Int((ContinuousClock.now - said) / .milliseconds(1)) }

    /// What he has just said.
    init(text: String, isCalled: Bool, byPhrase: Bool) {
        (id, self.text, self.isCalled, self.byPhrase, plan, answer) = (UUID(), text, isCalled, byPhrase, nil, nil)
    }

    /// A plan that he starts. `text` is what he reads of it meanwhile.
    init(text: String, plan: KeptPlans.Start) {
        (id, self.text, isCalled, byPhrase, self.plan, answer) = (UUID(), text, true, false, plan, nil)
    }

    /// His answer to what the job with this number waits for. Nil if no app has given it its number.
    init?(resting job: String, said words: String, _ given: Given) {
        guard let id = UUID(uuidString: job) else { return nil }
        (self.id, text, isCalled, byPhrase, plan, answer) = (id, words, true, false, nil, given)
    }
}

/// Work for later, as the Mac or the agent in this app keeps it. A Mac from before tells only the first three and `watch`.
struct Plan: Codable, Identifiable, Equatable, Sendable {
    enum Kind: String, Codable, Sendable { case once, weekly, place }

    /// How the last time went.
    struct Last: Codable, Equatable, Sendable {
        /// When it came due: "2026-12-29T08:00:00".
        let at: String
        /// What he has heard of it, or is to hear.
        let text: String
        let hasWorked: Bool

        private enum CodingKeys: String, CodingKey {
            case at, text
            case hasWorked = "has_worked"
        }
    }

    let id: Int
    let when: String
    let task: String
    /// Only of a plan of a place.
    var watch: Watched? = nil
    /// Goes back letter for letter with whatever he does to this plan: its number is given again, and it may have changed since.
    var since: String? = nil
    var kind: Kind? = nil
    /// Of a weekly one, 1 is Monday.
    var days: [Int]? = nil
    /// Of a place, whether it is for every time.
    var isEvery: Bool? = nil
    var isPaused: Bool? = nil
    var isRunning: Bool? = nil
    /// "2026-12-30T08:00:00". None for a place, and none while it is paused.
    var next: String? = nil
    var last: Last? = nil

    private enum CodingKeys: String, CodingKey {
        case id, when, task, watch, since, kind, days, next, last
        case isEvery = "is_every"
        case isPaused = "is_paused"
        case isRunning = "is_running"
    }
}

/// What he does to a plan. Whoever keeps it does nothing if it does not stand there any more as he saw it.
struct PlanChange: Encodable, Equatable, Sendable {
    enum Kind: Equatable, Sendable { case remove, pause, goOn, run }

    let plan: Plan
    let kind: Kind
    /// What the clock shows, for the agent in this app.
    var localTime: String? = nil

    /// A Mac from before only takes plans away.
    var isKnown: Bool { kind == .remove || plan.since != nil }

    private enum Key: String, CodingKey {
        case type, id, task, since
        case isPaused = "is_paused"
        case localTime = "local_time"
    }

    func encode(to encoder: any Encoder) throws {
        var fields = encoder.container(keyedBy: Key.self)
        try fields.encode(plan.id, forKey: .id)
        try fields.encode(plan.task, forKey: .task)
        try fields.encodeIfPresent(plan.since, forKey: .since)
        try fields.encodeIfPresent(localTime, forKey: .localTime)
        switch kind {
        case .remove: try fields.encode("unplan", forKey: .type)
        case .run: try fields.encode("run_plan", forKey: .type)
        case .pause, .goOn:
            try fields.encode("pause_plan", forKey: .type)
            try fields.encode(kind == .pause, forKey: .isPaused)
        }
    }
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
        case hello, ready, pong, known, working, missed, heard, helpers, note, picture, writing, look, ask, expired, leaving, order, done, opening, answer, failed, rests, report, plans, memory, brains, notices, job, bell, introduction, visitor, recounts, recounted
        case atOnce = "at_once"
        #if DEBUG
        case rehearse
        #endif
    }
    let type: Kind
    let text: String?
    /// What is being done just now, for its sign.
    let doing: Doing?
    /// What the agent has looked at, and where that was.
    let jpeg: Data?
    let name: String?
    /// So many of his words were heard, or so many requests are done at once.
    let count: Int?
    /// This Mac reads what he adds to a request. One from before does not say so.
    let takesAttachments: Bool?
    /// Who looks something up for a request, and what one of them lets another one know.
    let helpers: [Helper]?
    let from: String?
    let to: String?
    /// The errand this is about. The agent in the app does only one and does not say so (`Here`).
    var task: String?
    let nonce: String?
    let proof: String?
    let secureVersion: Int?
    /// What a report is about: something that was planned.
    let request: String?
    let hasWorked: Bool?
    /// What a Mac that leaves has learned did not come along, or not all of it.
    let isLeftBehind: Bool?
    let plans: [Plan]?
    let notices: [String]?
    let question: String?
    let place: String?
    let content: String?
    let yes: String?
    /// The entry of the vault that a question is about.
    let vault: String?
    /// The `Inquiry.id` of a question for whose answer nobody waits any more.
    let about: String?
    /// The number of an order, or of a request whose moments were named.
    let id: String?
    let moments: [Trail.Named]?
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

    struct Helper: Decodable, Equatable {
        enum State: String, Decodable { case waiting, running, done, failed }

        let name: String
        /// What it is at, or how its result begins.
        let line: String
        let state: State
        let seconds: Int
    }

    var inquiry: Inquiry? {
        guard let question, let place, let content, let yes else { return nil }
        var inquiry = Inquiry(question: question, place: place, content: content, yes: yes, no: Inquiry.goBack)
        inquiry.vault = vault
        return inquiry
    }

    private enum CodingKeys: String, CodingKey {
        case type, text, doing, name, count, helpers, from, to, task, nonce, proof, request, plans, notices, question, place, content, yes, vault, about, id, moments, order, rows, names, forgotten, used, providers, job, address, record, link
        case jpeg = "jpeg_b64"
        case hasWorked = "has_worked"
        case isLeftBehind = "is_left_behind"
        case secureVersion = "secure_version"
        case takesAttachments = "takes_attachments"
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
    /// While something is being done, hanging up ends it. Mobile data stood still for 5 s once, and the answer was 40 ms late (2026-12-27).
    private static let timeToFindBack = Duration.seconds(10)
    private static let secondsToPickUp = 5
    private static let addressKey = "macAddress"
    private static let mostStrangers = 4
    /// As many as the tunnel keeps (`ios/Route/Diary.swift`).
    private static let mostUnsaid = 80

    var onMessage: (FromMac) -> Void = { _ in }
    /// The Mac wants something done on the phone itself: a number, and what, as it wrote it. Passed on unread.
    var onWork: (UUID, Int, String) -> Void = { _, _, _ in }
    /// What the Mac says about what it has learned: a piece of it, or that everything is to be forgotten. With the number of the line it came on, and
    /// passed on unread.
    var onLearned: (UUID, String) -> Void = { _, _ in }
    /// What this phone lets the Mac in with, for the tunnel of this app.
    var onIntroduction: (Data) -> Void = { _ in }
    /// Whether the tunnel of this app can go in by itself, so that the Mac need not tell it again how.
    var isIntroduced = false
    /// Called whenever a Mac has come in and when it has gone.
    var onChange: (Bool) -> Void = { _ in }
    var onReplacement: () -> Void = {}
    /// The owner wants no Mac, and the Mac knows it. Whoever comes in all the same is let in, to be told once more.
    var isLeftAlone: () -> Bool = { false }
    private(set) var pairingID = UUID()
    private var storedKey = Key.read()
    private var key: Key? { storedKey.key }
    var pairing: MacPairing { storedKey.pairing }
    /// Whether this Mac was told the apps on this connection, so a broken line is told again on the next one. It keeps them on its disk, and the list is some 25 KB.
    private(set) var hasToldApps = false
    /// Whether the Mac on the line names the moments of a request. One from before never says so.
    private(set) var recounts = false
    private var listener: NWListener?
    private var opened = ContinuousClock.now
    /// Whoever proved to know the key last.
    private var mac: Caller?
    /// Have not proved anything yet and cannot push the Mac out.
    private var strangers: [Caller] = []
    /// The Mac this app has called itself, whether it has answered or not.
    private var called: Caller?
    private var check: Task<Void, Never>?
    /// When whoever is being asked is given up.
    private var checkEnds = ContinuousClock.now
    /// Notes from before the Mac was there.
    private var unsaid: [ToMac] = []

    var isPaired: Bool { key != nil }
    #if DEBUG
    /// The Mac that a test plays. It is on the line, and hears what is sent.
    var played: ((ToMac) -> Void)?
    var isConnected: Bool { mac != nil || played != nil }
    #else
    var isConnected: Bool { mac != nil }
    #endif
    /// The Mac is on the line, but not in the phone.
    var isCall: Bool { mac != nil && mac === called }

    /// Call now and then while the Mac does something: one that has gone to sleep says nothing, and iOS notices after 45 s. It answers while
    /// it works, too, but on a slow network not at once.
    func seeWhetherItIsThere() {
        if let mac { ask(mac, patience: Self.timeToFindBack) }
    }

    /// Call whenever the app comes to life, and now and then for as long as no Mac is there: iOS closes the door of an app that
    /// slept, and a network can go without a word.
    func open() {
        if let mac { return ask(mac, patience: Self.timeToAnswer) }
        if let listener, case .ready = listener.state, ContinuousClock.now - opened < Self.timeToBelieve { return ring() }
        listener?.stateUpdateHandler = nil
        listener?.newConnectionHandler = nil
        listener?.cancel()
        let parameters = NWParameters(tls: nil, tcp: Self.lasting())
        parameters.allowLocalEndpointReuse = true
        guard let listener = try? NWListener(using: parameters, on: Self.port) else { return }
        listener.newConnectionHandler = { [weak self, weak listener] connection in
            MainActor.assumeIsolated {
                guard let self, let listener, self.listener === listener else { return connection.cancel() }
                self.accept(connection)
            }
        }
        listener.stateUpdateHandler = { [weak self, weak listener] state in
            MainActor.assumeIsolated {
                guard let self, let listener, self.listener === listener else { return }
                if case .ready = state { self.ring() }
            }
        }
        self.listener = listener
        listener.start(queue: .main)
        opened = .now
    }

    func isPaired(with other: Key) -> Bool { key == other }

    func replace(with new: Key) -> Bool {
        guard key != new else { return true }
        guard new.save() else { return false }
        let retired = [mac, called].compactMap { $0 } + strangers
        // Detach all old callers before any cancellation callback can run.
        mac = nil
        called = nil
        strangers.removeAll()
        listener?.newConnectionHandler = nil
        listener?.stateUpdateHandler = nil
        listener?.cancel()
        listener = nil
        check?.cancel()
        check = nil
        storedKey = (new, .paired)
        pairingID = UUID()
        (hasToldApps, recounts) = (false, false)
        unsaid.removeAll()
        UserDefaults.standard.removeObject(forKey: Self.addressKey)
        retired.forEach { $0.hangUp() }
        onReplacement()
        onChange(false)
        open()
        return true
    }

    func send(_ message: ToMac) {
        if let mac { return mac.send(message) }
        #if DEBUG
        if let played { return played(message) }
        #endif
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

    func serves(_ origin: UUID) -> Bool { mac?.id == origin }

    func answer(_ id: Int, with reply: String, from origin: UUID) {
        guard serves(origin), isCall else { return }
        mac?.send(line: #"{"type":"bridge_result","id":\#(id),"reply":\#(reply)}"#)
    }

    /// What the engine says to a piece, as it said it.
    func answer(learned reply: String, from origin: UUID) {
        if serves(origin) { mac?.send(line: reply) }
    }

    /// `{"type":"along","id":"…","part":0,…}` or `{"type":"let_go"}`
    static func isLearned(_ line: Data) -> Bool { [#"{"type":"along","#, #"{"type":"let_go"}"#].contains { line.starts(with: Data($0.utf8)) } }

    /// `{"type":"bridge","id":7,"op":{…}}`. What is asked may be long and is the engine's business, so only its beginning is looked at.
    static func work(in line: Data) -> (Int, String)? {
        let text = String(decoding: line, as: UTF8.self)
        guard let head = text.prefixMatch(of: /\{"type":"bridge","id":(\d+),"op":/), let id = Int(head.1), text.hasSuffix("}") else { return nil }
        return (id, String(text[head.range.upperBound...].dropLast()))
    }

    /// A Mac that is connected to the phone hears the last, one that lets it sleep only the first two.
    private func ring() {
        if !isLeftAlone(), let address = UserDefaults.standard.string(forKey: Self.addressKey) {
            PrivateNetwork.ring(at: address)
            call(address)
        }
        // only a Mac that is in this phone hears it, and one that should not be there is to come and be told
        CFNotificationCenterPostNotification(CFNotificationCenterGetDarwinNotifyCenter(), CFNotificationName(Self.bell as CFString), nil, nil, true)
    }

    /// Whether a Mac that is not in this phone can be called at all.
    var canCall: Bool { UserDefaults.standard.string(forKey: Self.addressKey) != nil && PrivateNetwork.address != nil }

    /// Without the private network the address may be somebody else's, who could not prove anything, but need not be asked either.
    private func call(_ address: String) {
        guard called == nil, isPaired, PrivateNetwork.address != nil else { return }
        let tcp = Self.lasting()
        // iOS would go on for more than a minute, and nobody else is called meanwhile
        tcp.connectionTimeout = Self.secondsToPickUp
        guard makeRoom() else { return }
        let caller = begin(NWConnection(host: NWEndpoint.Host(address), port: Self.callPort, using: NWParameters(tls: nil, tcp: tcp)), context: .called)
        called = caller
        start(caller)
    }

    /// A line that has died says nothing, and the Mac's end notices alone; not sooner than that one, or a short outage would cost it.
    private static func lasting() -> NWProtocolTCP.Options {
        let tcp = NWProtocolTCP.Options()
        (tcp.enableKeepalive, tcp.keepaliveIdle, tcp.keepaliveInterval, tcp.keepaliveCount, tcp.noDelay) = (true, 20, 5, 5, true)
        return tcp
    }

    /// A Mac that does not answer has gone; another one, or the same one again, may come in its place.
    private func ask(_ mac: Caller, patience: Duration) {
        // whoever has less patience than the one before does not wait for that one
        let ends = ContinuousClock.now + patience
        guard check == nil || ends < checkEnds else { return }
        check?.cancel()
        checkEnds = ends
        check = Task { [weak self, weak mac] in
            try? await Task.sleep(until: ends)
            guard !Task.isCancelled, let self, let mac, self.mac === mac else { return }
            self.check = nil
            mac.hangUp()
        }
        mac.send(.ping)
    }

    /// The entered and called doors share the same limit on unfinished authentication.
    private func makeRoom() -> Bool {
        let pendingCall = called != nil && called !== mac ? 1 : 0
        if strangers.count + pendingCall >= Self.mostStrangers {
            guard !strangers.isEmpty else { return false }
            strangers.removeFirst().hangUp()
        }
        return true
    }

    private func accept(_ connection: NWConnection) {
        guard Self.isTunnel(connection.endpoint), makeRoom() else { return connection.cancel() }
        let caller = begin(connection, context: .entered)
        strangers.append(caller)
        start(caller)
    }

    /// Whoever called whom, this app says the first word.
    private func begin(_ connection: NWConnection, context: SecureRecords.Context) -> Caller {
        let caller = Caller(connection, context: context)
        caller.onGreeting = { [weak self, weak caller] line in
            guard let self, let caller else { throw SecureRecords.Failure.closed }
            return try self.greet(line, from: caller)
        }
        caller.onReady = { [weak self, weak caller] in
            guard let self, let caller else { throw SecureRecords.Failure.closed }
            try self.ready(caller)
        }
        caller.onLine = { [weak self, weak caller] line in
            guard let self, let caller else { throw SecureRecords.Failure.closed }
            try self.take(line, from: caller)
        }
        caller.onProgress = { [weak self, weak caller] in
            guard let self, let caller, caller === mac else { return }
            check?.cancel()
            check = nil
        }
        caller.onEnd = { [weak self, weak caller] in if let caller { self?.leave(caller) } }
        return caller
    }

    private func start(_ caller: Caller) {
        caller.start(greeting: .hello(nonce: caller.nonce, isPaired: isPaired, hasIntroduction: isIntroduced))
    }

    private static func isTunnel(_ endpoint: NWEndpoint) -> Bool {
        guard case let .hostPort(.ipv6(address), _) = endpoint else { return false }
        // every app on this phone can come from its address in the owner's private network, which begins with fd as well
        return address.rawValue.first == 0xFD && !address.rawValue.starts(with: [0xFD, 0x7A, 0x11, 0x5C, 0xA1, 0xE0])
    }

    private func isPending(_ caller: Caller) -> Bool {
        caller === called || strangers.contains { $0 === caller }
    }

    /// Called only by the reader after encrypted Ready, never by the plaintext greeting.
    private func ready(_ caller: Caller) throws {
        guard isPending(caller), !caller.isReady else { throw SecureRecords.Failure.authentication }
        caller.becameReady()
        strangers.removeAll { $0 === caller }
        let last = mac
        mac = caller
        (hasToldApps, recounts) = (false, false)
        check?.cancel()
        check = nil
        last?.hangUp()
        onChange(true)
        guard mac === caller else { return }
        let saved = unsaid
        unsaid = []
        for item in saved where mac === caller { caller.send(item) }
    }

    private func take(_ line: Data, from caller: Caller) throws {
        guard caller === mac else { throw SecureRecords.Failure.closed }
        check?.cancel()
        check = nil
        // Only a Mac that this app has called itself wants anything done by it.
        if caller === called, let (id, op) = Self.work(in: line) { return onWork(caller.id, id, op) }
        if Self.isLearned(line) { return onLearned(caller.id, String(decoding: line, as: UTF8.self)) }
        // Authenticated application messages may have kinds we do not know yet.
        guard let message = CompanionReader.decodeApplication(FromMac.self, from: line, onFailure: {
            caller.send(.note("cannot read what the Mac says: \($0)"))
        }) else { return }
        switch message.type {
        case .hello, .ready: throw SecureRecords.Failure.authentication
        case .pong: break
        case .recounts: recounts = true
        case .bell:
            if let address = message.address, let proof = message.proof { believe(address, proof) }
        case .introduction: if let locked = message.record, let record = caller.open(locked) { onIntroduction(record) }
        default: onMessage(message)
        }
    }

    /// The only plaintext message the app reads. Its proof covers both fresh challenges and the exact hello bytes.
    private func greet(_ line: Data, from caller: Caller) throws -> SecureRecords {
        guard isPending(caller), let key, let digest = caller.helloDigest else { throw SecureRecords.Failure.authentication }
        let message = try JSONDecoder().decode(FromMac.self, from: line)
        guard message.type == .hello else { throw SecureRecords.Failure.authentication }
        guard message.secureVersion == CompanionProof.version else { throw SecureRecords.Failure.authentication }
        guard let theirs = message.nonce, let proof = message.proof else { throw SecureRecords.Failure.authentication }
        let (reply, records) = try key.protect(app: caller.nonce, mac: theirs, digest: digest, proof: proof, context: caller.context)
        caller.seal = key.seal(for: "introduction", caller.nonce, theirs)
        try caller.prove(reply)
        return records
    }

    private func leave(_ caller: Caller) {
        strangers.removeAll { $0 === caller }
        if caller === called { called = nil }
        guard caller === mac else { return }
        (mac, recounts) = (nil, false)
        check?.cancel()
        check = nil
        onChange(false)
        // if this app still runs, it was only the connection that broke
        open()
    }
}

/// A Mac we called may still be opening its way to the phone. Once its first byte arrives, it has no more proof time than an incoming caller.
struct CallerDeadline {
    private static let timeToProve = Duration.seconds(3)
    /// Includes dialing and the Mac's wait to open its way (up to 10 s); proof gets its own three seconds after the first byte.
    private static let timeToAnswer = Duration.seconds(15)

    private var waitingForFirstByte: Bool
    private(set) var until: ContinuousClock.Instant

    init(_ context: SecureRecords.Context, at start: ContinuousClock.Instant) {
        waitingForFirstByte = context == .called
        until = start.advanced(by: context == .called ? Self.timeToAnswer : Self.timeToProve)
    }

    mutating func acceptsBytes(at now: ContinuousClock.Instant) -> Bool {
        guard now < until else { return false }
        if waitingForFirstByte {
            waitingForFirstByte = false
            until = now.advanced(by: Self.timeToProve)
        }
        return true
    }
}

/// One connection. Only its initial greeting and proof are JSON lines; everything after that is a protected record.
@MainActor
private final class Caller {
    let nonce = CompanionProof.freshNonce()
    let id = UUID()
    let context: SecureRecords.Context
    /// The separate introduction envelope stays as it was.
    var seal: SymmetricKey?
    private(set) var helloDigest: String?
    private(set) var isReady = false
    var onGreeting: (Data) throws -> SecureRecords = { _ in throw SecureRecords.Failure.authentication }
    var onReady: () throws -> Void = { throw SecureRecords.Failure.authentication }
    var onLine: (Data) throws -> Void = { _ in }
    /// Some more of a long line has gone out. Nothing that is said after it is answered before all of it is there, which takes 16 s for 6 MB at 400 KB/s (measured 2027-01-02).
    var onProgress: () -> Void = {}
    var onEnd: () -> Void = {}

    private let connection: NWConnection
    private let reader = CompanionReader()
    private var sentHello = false
    private var sentProof = false
    private var ended = false
    private var window: CallerDeadline
    private var deadline: Task<Void, Never>?

    init(_ connection: NWConnection, context: SecureRecords.Context) {
        self.connection = connection
        self.context = context
        window = CallerDeadline(context, at: .now)
    }

    func start(greeting: ToMac) {
        guard let hello = try? JSONEncoder().encode(greeting), hello.count <= CompanionReader.greetingLimit else { return hangUp() }
        helloDigest = CompanionProof.digest(hello)
        endAtDeadline()
        connection.stateUpdateHandler = { [weak self] state in
            MainActor.assumeIsolated {
                guard let self, !self.ended else { return }
                switch state {
                case .ready:
                    if !self.sentHello {
                        self.sentHello = true
                        self.write(hello + Data([10]))
                    }
                case .waiting, .failed, .cancelled: self.hangUp()
                default: break
                }
            }
        }
        connection.start(queue: .main)
        receive()
    }

    private func endAtDeadline() {
        deadline?.cancel()
        let until = window.until
        deadline = Task { [weak self] in
            do { try await ContinuousClock().sleep(until: until) } catch { return }
            guard !Task.isCancelled else { return }
            self?.hangUp()
        }
    }

    func prove(_ proof: String) throws {
        guard !ended, sentHello, !sentProof, !isReady else { throw SecureRecords.Failure.authentication }
        let line = try JSONEncoder().encode(ToMac.proof(proof))
        guard line.count <= CompanionReader.greetingLimit else { throw SecureRecords.Failure.length }
        sentProof = true
        write(line + Data([10]))
    }

    func becameReady() {
        isReady = true
        deadline?.cancel()
        deadline = nil
    }

    func send(_ message: ToMac) {
        guard isReady, !ended else { return }
        do { try sendProtected(JSONEncoder().encode(message)) } catch { hangUp() }
    }

    /// A pre-serialized JSON message uses the very same record layer.
    func send(line: String) {
        guard isReady, !ended else { return }
        do { try sendProtected(Data(line.utf8)) } catch { hangUp() }
    }

    private func sendProtected(_ data: Data) throws {
        let frame = try reader.seal(data)
        write(frame)
    }

    private static let longestPart = 1 << 16

    /// In parts, because iOS tells only of each as a whole that it has gone.
    private func write(_ data: Data) {
        guard !ended else { return }
        for start in stride(from: 0, to: data.count, by: Self.longestPart) {
            connection.send(content: data.dropFirst(start).prefix(Self.longestPart), completion: .contentProcessed { [weak self] error in
                MainActor.assumeIsolated {
                    guard let self else { return }
                    if error != nil { self.hangUp() } else if data.count > Self.longestPart { self.onProgress() }
                }
            })
        }
    }

    /// What the Mac has locked for this line's introduction.
    func open(_ locked: Data) -> Data? {
        guard isReady, !ended, let seal, let box = try? ChaChaPoly.SealedBox(combined: locked) else { return nil }
        return try? ChaChaPoly.open(box, using: seal)
    }

    func hangUp() {
        guard !ended else { return }
        ended = true
        isReady = false
        deadline?.cancel()
        deadline = nil
        reader.close()
        seal = nil
        helloDigest = nil
        connection.stateUpdateHandler = nil
        connection.cancel()
        onEnd()
    }

    private func receive() {
        guard !ended else { return }
        connection.receive(minimumIncompleteLength: 1, maximumLength: 65_536) { [weak self] data, _, isOver, error in
            MainActor.assumeIsolated {
                guard let self, !self.ended else { return }
                do {
                    if let data, !data.isEmpty {
                        if !self.isReady {
                            let previous = self.window.until
                            guard self.window.acceptsBytes(at: .now) else { return self.hangUp() }
                            if self.window.until != previous { self.endAtDeadline() }
                        }
                        try self.reader.receive(data, greeting: self.onGreeting, ready: self.onReady, record: self.onLine)
                    }
                    if isOver || error != nil { self.hangUp() } else { self.receive() }
                } catch { self.hangUp() }
            }
        }
    }
}
