import Foundation
import Network

/// Opens the way into this phone whenever iOS allows it, and has it ready for whoever wants something done.
actor Keeper {
    /// With no network at all the owner may be opening it for us, and is waiting.
    private static let eager = Duration.milliseconds(150)
    private static let eagerTries = 200
    private static let betweenTries = [Duration.zero, .seconds(1), .seconds(2), .seconds(4), .seconds(8), .seconds(16), .seconds(30)]
    private static let laterTries = Duration.seconds(300)
    /// Whoever has closed it on Wi-Fi may do so again, so each loss in a row waits longer. One that held so long begins anew.
    private static let afterLosses = [Duration.zero, .seconds(3), .seconds(10), .seconds(30), .seconds(60)]
    private static let timeToHold = Duration.seconds(60)
    /// So long after the last work the screen reader is let go, or it would keep the phone busy.
    private static let beforeRest = Duration.seconds(60)
    /// How the engine says that something may be broken. A refusal of iOS is not among it: that came over a way that works.
    private static let signsOfLoss = ["error", "ax_closed", "ax_timeout"].map { #"{"kind":"\#($0)""# }

    enum Network: String { case none, wifi, mobile }

    private(set) var state = RouteWire.State()
    private var interface: Int?
    private var holder: Holder?
    private var network = Network.none
    private var opening: Task<Void, Never>?
    private var resting: Task<Void, Never>?
    private var watching: Task<Void, Never>?
    private var opened = ContinuousClock.now
    private var losses = 0
    private var notBefore = ContinuousClock.now
    /// Told whenever the state has changed.
    private let tell: @Sendable () -> Void

    init(tell: @escaping @Sendable () -> Void) { self.tell = tell }

    /// The tunnel is up, as this interface.
    func begin(through interface: Int?) {
        self.interface = interface
        takeUp()
    }

    func introduce(_ record: Data) async {
        guard record != Known.introduction() else { return }
        Known.keep(introduction: record)
        await giveUp(because: "another introduction")
        holder = nil
        takeUp()
    }

    /// The tunnel has another address, so the way that was open leads nowhere, and nobody says so.
    func renew() async {
        await giveUp(because: "another address")
        takeUp()
    }

    private func giveUp(because reason: String) async {
        // one that is still being tried would say that it is open
        opening?.cancel()
        await opening?.value
        watching?.cancel()
        if state.hasWay { Diary.note("given up: \(reason)") }
        await holder?.drop()
        opening = nil
        change { ($0.hasWay, $0.routeFailures) = (false, nil) }
    }

    /// The phone was locked since it was started, and only now anything can be read.
    private func takeUp() {
        guard let interface else {
            guard state.routeFailure?.stage != .tunnelInterface else { return }
            let failure = RouteWire.Failure(stage: .tunnelInterface, ms: 0, port: nil, portSource: .notSelected, service: nil, error: "interface_unavailable")
            Diary.note("network \(network.rawValue) \(failure.logLine)")
            change { $0.routeFailures = [failure] }
            return
        }
        if holder == nil, let record = Known.introduction() { holder = Holder(interface: interface, record: record) }
        change { $0.isIntroduced = holder != nil }
        if holder == nil { Diary.note("nobody has introduced this phone to itself") }
        open()
    }

    func moved(to network: Network) async {
        guard network != self.network || !state.hasWay else { return }
        if network != self.network {
            Diary.note("network \(network.rawValue)")
            opening?.cancel()
            opening = nil
        }
        self.network = network
        change { $0.isShutOut = network == .mobile }
        await check()
    }

    /// Whether the way is still there. Only iOS wakes this process now and then, so it is asked when something has happened and not by the clock.
    func check() async {
        guard let holder else { return takeUp() }
        guard state.hasWay || opening == nil else { return }
        // whoever watches it hears of its end and why
        if await holder.state().isOpen == true { isOpen(holder, "found open") } else if !state.hasWay { open() }
    }

    func joined(_ place: Known.Place?, login: URL?, problem: String?) {
        change { ($0.address, $0.login, $0.problem) = (place?.address4, login, problem) }
    }

    /// The answer of the engine to what the Mac wants done.
    func work(_ op: String) async -> String {
        guard let holder else { return #"{"kind":"error","text":"this phone has not been introduced to itself yet"}"# }
        resting?.cancel()
        let attemptedOn = network
        let answer = await holder.work(op)
        rest(in: Self.beforeRest)
        if let failure = answer?.failure {
            if state.routeFailure?.sameCause(as: failure) != true {
                Diary.note("network \(attemptedOn.rawValue) \(failure.logLine)")
                // The tunnel may have closed before the reply about its service arrived.
                if holder === self.holder, state.hasWay || state.routeFailures == nil {
                    change { $0.routeFailures = [failure] }
                }
            }
        } else if answer != nil, holder === self.holder, state.hasWay, state.routeFailure?.stage == .service {
            change { $0.routeFailures = nil }
        }
        if answer.map({ answer in Self.signsOfLoss.contains { answer.reply.hasPrefix($0) } }) ?? true { Task { await check() } }
        return answer?.reply ?? #"{"kind":"ax_closed"}"#
    }

    func rest(in time: Duration) {
        resting?.cancel()
        resting = Task { [holder] in
            try? await Task.sleep(for: time)
            guard !Task.isCancelled else { return }
            _ = await holder?.rest()
        }
    }

    // MARK: going in

    private func open() {
        guard let holder, !state.hasWay, opening == nil else { return }
        // on mobile data iOS says no within milliseconds, whoever asks
        guard network != .mobile else { return }
        let pauses = network == .none ? Array(repeating: Self.eager, count: Self.eagerTries) : Self.betweenTries
        opening = Task {
            // without any network every moment counts
            if network == .wifi { try? await Task.sleep(until: notBefore) }
            for pause in pauses {
                if await tries(holder, after: pause) { return }
            }
            while !Task.isCancelled {
                if await tries(holder, after: Self.laterTries) { return }
            }
        }
    }

    private func tries(_ holder: Holder, after pause: Duration) async -> Bool {
        try? await Task.sleep(for: pause)
        guard !Task.isCancelled else { return true }
        let answer = await holder.open()
        guard !Task.isCancelled else { return true }
        switch answer {
        case let .ready(ms, failures):
            _ = record(failures)
            isOpen(holder, "open after \(Int(ms)) ms")
            return true
        case let .failed(failures):
            let recorded = record(failures)
            change { $0.routeFailures = recorded }
            return false
        }
    }

    private func record(_ failures: [RouteWire.Failure]) -> [RouteWire.Failure] {
        failures.map { failure in
            if let known = state.routeFailures?.first(where: { $0.sameCause(as: failure) }) { return known }
            Diary.note("network \(network.rawValue) \(failure.logLine)")
            return failure
        }
    }

    private func isOpen(_ holder: Holder, _ how: String) {
        guard !state.hasWay else { return }
        Diary.note("\(how), network \(network.rawValue)")
        opening?.cancel()
        opening = nil
        opened = .now
        change { ($0.hasWay, $0.routeFailures) = (true, nil) }
        watch(holder)
    }

    /// iOS may close it at home, where it can be opened again. Whoever notices only outside is too late.
    private func watch(_ holder: Holder) {
        watching?.cancel()
        watching = Task {
            let why = await holder.untilGone()
            guard !Task.isCancelled else { return }
            let held = ContinuousClock.now - opened
            Diary.note("gone after \(held.components.seconds) s, network \(network.rawValue): \(why)")
            losses = held > Self.timeToHold ? 0 : min(losses + 1, Self.afterLosses.count - 1)
            notBefore = .now + Self.afterLosses[losses]
            change { $0.hasWay = false }
            open()
        }
    }

    private func change(_ how: (inout RouteWire.State) -> Void) {
        var new = state
        how(&new)
        guard new != state else { return }
        state = new
        tell()
    }
}
