import Foundation
import FreefallRouteEngine
import Network

/// Holds the way into the phone, inside the tunnel. iOS puts the app to sleep half a minute after it has left the screen and takes its
/// connections, but not its tunnel, and outside no new way is to be had.
actor Holder: RouteHolding {
    /// What the engine says (`route/src/lib.rs`).
    struct Answer: Decodable, Sendable {
        let kind: String
        let ms: Double?
        let wasOpen: Bool?
        let isOpen: Bool?
        let answers: Bool?
        let things: Int?
        let isLocked: Bool?
        /// The services had to be opened for it.
        let wasAnew: Bool?
        let why: String?

        private enum CodingKeys: String, CodingKey {
            case kind, ms, answers, things, why
            case wasOpen = "was_open"
            case isOpen = "is_open"
            case isLocked = "is_locked"
            case wasAnew = "was_anew"
        }

        static func failed(_ why: String) -> Self { Self(kind: "failed", ms: nil, wasOpen: nil, isOpen: false, answers: nil, things: nil, isLocked: nil, wasAnew: nil, why: why) }
    }

    private struct OpenFailure: Decodable {
        let failure: RouteWire.Failure
    }

    enum Opening {
        case ready(ms: Double, port: UInt16, after: [RouteWire.Failure])
        case failed([RouteWire.Failure])
    }

    struct Work {
        let reply: String
        let failure: RouteWire.Failure?
    }

    /// Where iOS mostly opens the door for whoever wants in.
    private static let usual: UInt16 = 49152
    private static let afterBrokenMount: TimeInterval = 3600

    /// The interface of the tunnel. iOS leads what a tunnel sends past itself unless it names it.
    private let interface: Int
    private let record: Data
    private var last: UInt16?

    init(interface: Int, record: Data) {
        self.interface = interface
        self.record = record
    }

    /// Goes in once, unless the way is open. Tries again are up to whoever asks: he knows whether mobile data is off just now.
    func open() async -> Opening {
        var failures: [RouteWire.Failure] = []
        for (port, source) in await doors() {
            let start = ContinuousClock.now
            let line = await Self.tell(Self.wish("open", at: port, source, through: interface), with: record)
            let data = Data(line.utf8)
            let decoder = JSONDecoder()
            if let answer = try? decoder.decode(Answer.self, from: data), answer.kind == "open" {
                last = port
                return .ready(ms: answer.ms ?? 0, port: port, after: failures)
            }
            if let answer = try? decoder.decode(OpenFailure.self, from: data) {
                failures.append(answer.failure)
            } else {
                let took = (ContinuousClock.now - start).components
                let ms = UInt64(took.seconds) * 1_000 + UInt64(took.attoseconds / 1_000_000_000_000_000)
                failures.append(.init(stage: .engine, ms: ms, port: port, portSource: source, service: nil, error: "invalid_engine_answer"))
            }
        }
        return .failed(failures)
    }

    /// What the engine answers to the Mac. Nil if there was nobody to ask.
    func work(_ op: String) async -> Work? {
        let line = await Self.tell(#"{"do":"work","op":\#(op)}"#, with: nil)
        guard let head = line.prefixMatch(of: /\{"kind":"worked","slow":"([^"]*)",(?:"failure":(null|\{(?:[^"{}]|"(?:[^"\\]|\\.)*")*\}),)?"reply":/), line.hasSuffix("}") else { return nil }
        if !head.1.isEmpty { Diary.note(String(head.1)) }
        let failure: RouteWire.Failure?
        if let diagnostic = head.2, diagnostic != "null" {
            do {
                failure = try JSONDecoder().decode(RouteWire.Failure.self, from: Data(diagnostic.utf8))
            } catch {
                Diary.note("unreadable service diagnostic")
                failure = nil
            }
        } else {
            failure = nil
        }
        return Work(reply: String(line[head.range.upperBound...].dropLast()), failure: failure)
    }

    func isOpen() async -> Bool { await ask(#"{"do":"ask"}"#, with: nil).isOpen == true }
    func look() async -> Answer { await ask(#"{"do":"look"}"#, with: nil) }
    func drop() async { _ = await ask(#"{"do":"drop"}"#, with: nil) }
    /// Returns when the way that is open now has ended, and why.
    func untilGone() async -> String { await ask(#"{"do":"gone"}"#, with: nil).why ?? "?" }
    func rest() async { _ = await ask(#"{"do":"rest"}"#, with: nil) }

    private struct Accepted: Decodable {
        let record: Data
    }

    /// How the engine begins when he did not come in time (`InvitationError::TooLate`).
    static let tooLate = "nobody agreed in time"

    enum Invited {
        case accepted(Data)
        case failed(String)
    }

    /// Returns what lets one in, once the owner has let the phone pair with itself.
    static func invite(as name: String) async -> Invited {
        let answer = Data(await tell(#"{"do":"invite","name":"\#(name)"}"#, with: nil).utf8)
        if let accepted = try? JSONDecoder().decode(Accepted.self, from: answer) { return .accepted(accepted.record) }
        return .failed((try? JSONDecoder().decode(Answer.self, from: answer))?.why ?? "unreadable")
    }

    /// What the engine says about Apple's developer image. Without a question it is there.
    private struct Image: Decodable {
        let question: Data?
    }

    private struct Mount: Encodable {
        let `do` = "mount"
        let path: String
    }

    enum Imaged {
        case isThere
        case failed(String)
    }

    /// Whether the image is there, and nothing is fetched if it is not. Nil if the phone does not say.
    func hasImage() async -> Bool? {
        let answer = Data(await Self.tell(#"{"do":"image"}"#, with: nil).utf8)
        guard let said = try? JSONDecoder().decode(Answer.self, from: answer), said.kind == "image", let image = try? JSONDecoder().decode(Image.self, from: answer) else { return nil }
        return image.question == nil
    }

    /// Sees to it that Apple's developer image is mounted. The way stays open meanwhile and afterwards.
    func seeToImage() async -> Imaged {
        let answer = Data(await Self.tell(#"{"do":"image"}"#, with: nil).utf8)
        guard let said = try? JSONDecoder().decode(Answer.self, from: answer), said.kind == "image", let image = try? JSONDecoder().decode(Image.self, from: answer) else {
            return .failed((try? JSONDecoder().decode(Answer.self, from: answer))?.why ?? "unreadable")
        }
        guard let question = image.question else { return .isThere }
        // whoever was ended by iOS in the middle of it would be so again and again
        guard Known.mountBegan.map({ Date.now.timeIntervalSince($0) > Self.afterBrokenMount }) ?? true else { return .failed("the last time was not finished") }
        do {
            let disk = try await DeveloperImage.fetched()
            let ticket = try await DeveloperImage.ticket(for: question)
            let wish = try JSONEncoder().encode(Mount(path: disk.path(percentEncoded: false)))
            return await mount(String(decoding: wish, as: UTF8.self), with: ticket)
        } catch let error as DeveloperImage.Trouble {
            return .failed("\(error)")
        } catch {
            let error = error as NSError
            return .failed("\(error.domain) \(error.code)")
        }
    }

    private func mount(_ wish: String, with ticket: Data) async -> Imaged {
        Diary.note("mounts Apple's image")
        Known.mountBegan = .now
        // iOS ends the tunnel at 50 MB, and this takes more than anything else
        let watch = Task {
            var most = 0
            while !Task.isCancelled {
                most = max(most, Diary.megabytes)
                try? await Task.sleep(for: .milliseconds(20))
            }
            return most
        }
        let mounted = await ask(wish, with: ticket)
        watch.cancel()
        Known.mountBegan = nil
        Diary.note("Apple's image: \(mounted.kind), at most \(await watch.value) MB")
        // it is needed again only if the phone could not take it
        if mounted.kind != "failed" { DeveloperImage.forget() }
        return mounted.kind == "mounted" ? .isThere : .failed(mounted.why ?? "what was fetched is not Apple's image")
    }

    /// Whether the phone lets one in with this record.
    func isLetIn() async -> Bool {
        for (port, source) in await doors() where await ask(Self.wish("try", at: port, source, through: interface), with: record).kind == "let_in" { return true }
        return false
    }

    /// Where the phone may let one in, the likeliest first, each port once.
    private func doors() async -> [(UInt16, RouteWire.Failure.PortSource)] {
        var tried = Set<UInt16>()
        let candidates: [(UInt16?, RouteWire.Failure.PortSource)] = [(await Door.announced(), .bonjour), (last, .lastGood), (Self.usual, .usual)]
        return candidates.compactMap { port, source in port.flatMap { tried.insert($0).inserted ? ($0, source) : nil } }
    }

    private static func wish(_ what: String, at port: UInt16, _ source: RouteWire.Failure.PortSource, through interface: Int) -> String {
        #"{"do":"\#(what)","port":\#(port),"port_source":"\#(source.rawValue)","through":\#(interface)}"#
    }

    private func ask(_ wish: String, with record: Data?) async -> Answer {
        (try? JSONDecoder().decode(Answer.self, from: Data(await Self.tell(wish, with: record).utf8))) ?? .failed("unreadable")
    }

    private static func tell(_ wish: String, with record: Data?) async -> String {
        await withCheckedContinuation { (told: CheckedContinuation<String, Never>) in
            let context = Unmanaged.passRetained(Told(told)).toOpaque()
            let bytes = [UInt8](record ?? Data())
            freefall_route_ask(wish, bytes, bytes.count, { line, context in
                guard let context else { return }
                Unmanaged<Told>.fromOpaque(context).takeRetainedValue().told.resume(returning: line.map { String(cString: $0) } ?? "")
            }, context)
        }
    }

    private final class Told: Sendable {
        let told: CheckedContinuation<String, Never>
        init(_ told: CheckedContinuation<String, Never>) { self.told = told }
    }
}

/// The door the phone announces on itself. What others in the network announce is theirs, so only the loopback is looked at.
private enum Door {
    private static let patience = Duration.milliseconds(300)

    static func announced() async -> UInt16? {
        let parameters = NWParameters.tcp
        parameters.requiredInterfaceType = .loopback
        let browser = NWBrowser(for: .bonjour(type: "_remotepairing._tcp", domain: "local."), using: parameters)
        defer { browser.cancel() }
        let found = AsyncStream<NWEndpoint> { found in
            browser.browseResultsChangedHandler = { results, _ in results.first.map { _ = found.yield($0.endpoint) } }
            browser.start(queue: .global())
        }
        return await first(within: patience) {
            for await endpoint in found { return await port(of: endpoint) }
            return nil
        }
    }

    private static func port(of endpoint: NWEndpoint) async -> UInt16? {
        let connection = NWConnection(to: endpoint, using: .tcp)
        defer { connection.cancel() }
        let states = AsyncStream<NWConnection.State> { states in
            connection.stateUpdateHandler = { states.yield($0) }
            connection.start(queue: .global())
        }
        for await state in states {
            switch state {
            case .ready:
                guard case let .hostPort(_, port)? = connection.currentPath?.remoteEndpoint else { return nil }
                return port.rawValue
            case .failed, .cancelled: return nil
            default: continue
            }
        }
        return nil
    }

    private static func first(within time: Duration, _ work: @escaping @Sendable () async -> UInt16?) async -> UInt16? {
        await withTaskGroup(of: UInt16?.self) { group in
            group.addTask(operation: work)
            group.addTask {
                try? await Task.sleep(for: time)
                return nil
            }
            defer { group.cancelAll() }
            return await group.next() ?? nil
        }
    }
}
