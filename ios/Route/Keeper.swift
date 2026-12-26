import Foundation
import Network

/// Opens the way into this phone whenever iOS allows it, and has it ready for whoever wants something done.
actor Keeper {
    /// With no network at all the owner may be opening it for us, and is waiting.
    private static let eager = Duration.milliseconds(150)
    private static let eagerTries = 200
    private static let betweenTries = [Duration.zero, .seconds(1), .seconds(2), .seconds(4), .seconds(8), .seconds(16), .seconds(30)]
    private static let laterTries = Duration.seconds(300)
    /// Whoever has just closed it may do so again.
    private static let afterLoss = [Duration.seconds(3), .seconds(10), .seconds(30), .seconds(60)]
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
    /// Why it was not opened the last time.
    private var why = ""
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
        await giveUp()
        holder = nil
        takeUp()
    }

    /// The tunnel has another address, so the way that was open leads nowhere, and nobody says so.
    func renew() async {
        await giveUp()
        takeUp()
    }

    private func giveUp() async {
        // one that is still being tried would say that it is open
        opening?.cancel()
        watching?.cancel()
        await opening?.value
        await holder?.drop()
        change { $0.hasWay = false }
    }

    /// The phone was locked since it was started, and only now anything can be read.
    private func takeUp() {
        if holder == nil, let interface, let record = Known.introduction() { holder = Holder(interface: interface, record: record) }
        change { $0.isIntroduced = holder != nil }
        if holder == nil { Diary.note(interface == nil ? "iOS does not say which interface the tunnel is" : "nobody has introduced this phone to itself") }
        open()
    }

    func moved(to network: Network) async {
        guard network != self.network || !state.hasWay else { return }
        if network != self.network { Diary.note("network \(network.rawValue)") }
        self.network = network
        change { $0.isShutOut = network == .mobile }
        await check()
    }

    /// Whether the way is still there. Only iOS wakes this process now and then, so it is asked when something has happened and not by the clock.
    func check() async {
        guard let holder else { return takeUp() }
        let isOpen = await holder.state().isOpen == true
        if !isOpen, state.hasWay { Diary.note("not open any more when asked") }
        change { $0.hasWay = isOpen }
        if !isOpen { open() }
    }

    func joined(_ place: Known.Place?, login: URL?, problem: String?) {
        change { ($0.address, $0.login, $0.problem) = (place?.address4, login, problem) }
    }

    /// The answer of the engine to what the Mac wants done.
    func work(_ op: String) async -> String {
        guard let holder else { return #"{"kind":"error","text":"this phone has not been introduced to itself yet"}"# }
        resting?.cancel()
        let answer = await holder.work(op)
        rest(in: Self.beforeRest)
        if answer.map({ answer in Self.signsOfLoss.contains { answer.hasPrefix($0) } }) ?? true { Task { await check() } }
        return answer ?? #"{"kind":"ax_closed"}"#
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

    private func open() { open(after: network == .none ? Array(repeating: Self.eager, count: Self.eagerTries) : Self.betweenTries) }

    private func open(after pauses: [Duration]) {
        guard let holder, !state.hasWay else { return }
        opening?.cancel()
        // on mobile data iOS says no within milliseconds, whoever asks
        guard network != .mobile else { return }
        opening = Task {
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
        guard answer.kind == "open" else {
            if let why = answer.why, why != self.why {
                Diary.note("not opened, network \(network.rawValue): \(why)")
                self.why = why
            }
            return false
        }
        guard !Task.isCancelled else { return true }
        Diary.note("open after \(Int(answer.ms ?? 0)) ms, network \(network.rawValue)")
        (why, opened) = ("", .now)
        change { $0.hasWay = true }
        watch(holder)
        return true
    }

    /// iOS may close it at home, where it can be opened again. Whoever notices only outside is too late.
    private func watch(_ holder: Holder) {
        watching?.cancel()
        watching = Task {
            await holder.untilGone()
            guard !Task.isCancelled else { return }
            Diary.note("gone after \((ContinuousClock.now - opened).components.seconds) s, network \(network.rawValue)")
            change { $0.hasWay = false }
            if network == .none { open() } else { open(after: Self.afterLoss) }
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
