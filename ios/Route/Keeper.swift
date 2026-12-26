import Foundation
import Network

/// Opens the way into this phone whenever iOS allows it, and has it ready for whoever wants something done.
actor Keeper {
    /// With no network at all the owner may be opening it for us, and is waiting.
    private static let eager = Duration.milliseconds(150)
    private static let eagerTries = 200
    private static let betweenTries = [Duration.zero, .seconds(1), .seconds(2), .seconds(4), .seconds(8), .seconds(16), .seconds(30)]
    private static let laterTries = Duration.seconds(300)
    /// So long after the last work the screen reader is let go, or it would keep the phone busy.
    private static let beforeRest = Duration.seconds(60)

    enum Network { case none, wifi, mobile }

    private(set) var state = RouteWire.State()
    private var interface: Int?
    private var holder: Holder?
    private var network = Network.none
    private var opening: Task<Void, Never>?
    private var resting: Task<Void, Never>?
    /// Told whenever the state has changed.
    private let tell: @Sendable () -> Void

    init(tell: @escaping @Sendable () -> Void) { self.tell = tell }

    /// The tunnel is up, as this interface.
    func begin(through interface: Int?) {
        self.interface = interface
        takeUp()
    }

    func introduce(_ record: Data) {
        guard record != Known.introduction() else { return }
        Known.keep(introduction: record)
        holder = nil
        takeUp()
    }

    /// The phone was locked since it was started, and only now anything can be read.
    private func takeUp() {
        if holder == nil, let interface, let record = Known.introduction() { holder = Holder(interface: interface, record: record) }
        change { $0.isIntroduced = holder != nil }
        open()
    }

    func moved(to network: Network) async {
        guard network != self.network || !state.hasWay else { return }
        self.network = network
        change { $0.isShutOut = network == .mobile }
        await check()
    }

    /// Whether the way is still there. Only iOS wakes this process now and then, so it is asked when something has happened and not by the clock.
    func check() async {
        guard let holder else { return takeUp() }
        let isOpen = await holder.state().isOpen == true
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
        if answer == nil { await check() }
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

    private func open() {
        guard let holder, !state.hasWay else { return }
        opening?.cancel()
        // on mobile data iOS says no within milliseconds, whoever asks
        guard network != .mobile else { return }
        let pauses = network == .none ? Array(repeating: Self.eager, count: Self.eagerTries) : Self.betweenTries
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
        guard await holder.open().kind == "open" else { return false }
        change { $0.hasWay = true }
        return true
    }

    private func change(_ how: (inout RouteWire.State) -> Void) {
        var new = state
        how(&new)
        guard new != state else { return }
        state = new
        tell()
    }
}
