import Foundation

/// The engine operations that affect whether the way is held.
protocol RouteHolding: Actor {
    func open() async -> Holder.Opening
    func isOpen() async -> Bool
    func drop() async
    func work(_ op: String) async -> Holder.Work?
    func rest() async
    func untilGone() async -> String
    func hasImage() async -> Bool?
    func seeToImage() async -> Holder.Imaged
}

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
    /// Before each try to have Apple's developer image mounted. After the last one the next Wi-Fi or the next way begins anew.
    private static let betweenImages = [Duration.zero, .seconds(5), .seconds(60), .seconds(600), .seconds(3600)]
    /// How the engine says that something may be broken. A refusal of iOS is not among it: that came over a way that works.
    private static let signsOfLoss = ["error", "ax_closed", "ax_timeout"].map { #"{"kind":"\#($0)""# }

    enum Network: String { case none, wifi, mobile }
    enum Update: Sendable { case state, diagnostics }

    private(set) var state = RouteWire.State()
    private var interface: Int?
    private var holder: (any RouteHolding)?
    private var network = Network.none
    private var opening: Task<Void, Never>?
    private var resting: Task<Void, Never>?
    private var watching: Task<Void, Never>?
    private var imaging: Task<Void, Never>?
    private var opened = ContinuousClock.now
    private var losses = 0
    private var notBefore = ContinuousClock.now
    /// Told whenever the state has changed.
    private let tell: @Sendable (Update) -> Void
    private let note: @Sendable (String) -> Void
    /// Stands in Settings under a name until the owner has agreed.
    private let inviting: @Sendable (String) async -> Holder.Invited

    init(tell: @escaping @Sendable (Update) -> Void) {
        self.init(holder: nil, inviting: Holder.invite, tell: tell, note: Diary.note)
    }

    init(
        holder: (any RouteHolding)?, inviting: @escaping @Sendable (String) async -> Holder.Invited,
        tell: @escaping @Sendable (Update) -> Void, note: @escaping @Sendable (String) -> Void
    ) {
        self.holder = holder
        self.inviting = inviting
        self.tell = tell
        self.note = note
    }

    /// The tunnel is up, as this interface.
    func begin(through interface: Int?) {
        self.interface = interface
        takeUp()
    }

    /// What a Mac has brought. The phone's own pairing goes before it.
    func introduce(_ record: Data) async {
        guard Known.introduction(by: .itself) == nil, record != Known.introduction(by: .mac) else { return }
        await goIn(with: record, by: .mac)
    }

    private func goIn(with record: Data, by whom: Known.Introducer) async {
        guard Known.keep(introduction: record, by: whom) else { return note("the introduction could not be kept") }
        await giveUp(because: "another introduction")
        holder = nil
        takeUp()
    }

    /// The phone pairs with itself, for which the owner goes to Settings. What was there before is given up only for what has let one in.
    func invite() {
        // the page of the settings finds its hosts in the network at hand
        guard network != .mobile else { return change { $0.invitation = .failed(.noWiFi) } }
        note("offered to pair with itself")
        // whoever is near sees it in his own settings, too, so the owner has to know which one is his
        let offer = RouteWire.Invitation.waiting(name: "Freefall \(Int.random(in: 1000...9999))")
        guard case let .waiting(name) = offer else { return }
        change { $0.invitation = offer }
        Task {
            let end = await accept(inviting(name))
            // another one may stand there by now
            change { if $0.invitation == offer { $0.invitation = end } }
        }
    }

    private func accept(_ invited: Holder.Invited) async -> RouteWire.Invitation? {
        switch invited {
        case let .failed(why):
            note("it did not pair with itself: \(why)")
            return .failed(why.hasPrefix(Holder.tooLate) ? .late : .refused)
        case let .accepted(record):
            guard let interface, await isLetIn(with: record, through: interface) else {
                note("paired with itself, but iOS lets nobody in with that")
                return .failed(.refused)
            }
            note("paired with itself")
            await goIn(with: record, by: .itself)
            return nil
        }
    }

    /// iOS writes down its part of the pairing a moment after ours.
    private func isLetIn(with record: Data, through interface: Int) async -> Bool {
        let new = Holder(interface: interface, record: record)
        for pause in [Duration.zero, .seconds(1), .seconds(3)] {
            try? await Task.sleep(for: pause)
            if await new.isLetIn() { return true }
        }
        return false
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
        imaging?.cancel()
        if state.hasWay { note("given up: \(reason)") }
        await holder?.drop()
        change { ($0.hasWay, $0.routeFailures, $0.image) = (false, nil, nil) }
    }

    /// The phone was locked since it was started, and only now anything can be read.
    private func takeUp() {
        if holder == nil, let interface, let record = Known.introduction(by: .itself) ?? Known.introduction(by: .mac) { holder = Holder(interface: interface, record: record) }
        change {
            $0.isIntroduced = holder != nil
            $0.isPairedWithItself = Known.introduction(by: .itself) != nil
            if interface != nil, $0.routeFailure?.portSource == .notSelected { $0.routeFailures = nil }
        }
        if holder == nil {
            if interface == nil {
                let failure = RouteWire.Failure(stage: .tunnelInterface, ms: 0, port: nil, portSource: .notSelected, service: nil, error: "interface_unavailable")
                let recorded = record([failure])
                change { $0.routeFailures = recorded }
            } else {
                note("nobody has introduced this phone to itself")
            }
        }
        open()
    }

    func moved(to network: Network) async {
        guard network != self.network || !state.hasWay else { return }
        if network != self.network { note("network \(network.rawValue)") }
        let hasMoved = network != self.network
        self.network = network
        // what failed in the last network is no news about this one
        change { ($0.isShutOut, $0.routeFailures) = (network == .mobile, hasMoved && !$0.hasWay ? nil : $0.routeFailures) }
        let hadWay = state.hasWay
        await check()
        // one that was found just now has begun it by itself
        guard hadWay, hasMoved, state.hasWay, let holder else { return }
        seeToImage(over: holder)
    }

    /// Whether the way is still there. Only iOS wakes this process now and then, so it is asked when something has happened and not by the clock.
    func check() async {
        guard let holder else { return takeUp() }
        // whoever watches it hears of its end and why
        if await holder.isOpen() { isOpen(holder, "found open") } else if !state.hasWay { open() }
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
                note("network \(attemptedOn.rawValue) \(failure.logLine)")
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
            await holder?.rest()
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

    private func tries(_ holder: any RouteHolding, after pause: Duration) async -> Bool {
        try? await Task.sleep(for: pause)
        guard !Task.isCancelled else { return true }
        let answer = await holder.open()
        switch answer {
        case let .ready(ms, port, failures):
            _ = record(failures)
            // the Mac calls there, too
            change { $0.port = port }
            // Keep it even if this attempt was cancelled. It may be the last one for a long time.
            isOpen(holder, "open after \(Int(ms)) ms")
            return true
        case let .failed(failures):
            let recorded = record(failures)
            if !state.hasWay { change { $0.routeFailures = recorded } }
            return false
        }
    }

    private func record(_ failures: [RouteWire.Failure]) -> [RouteWire.Failure] {
        failures.map { failure in
            if let known = state.routeFailures?.first(where: { $0.sameCause(as: failure) }) { return known }
            note("network \(network.rawValue) \(failure.logLine)")
            return failure
        }
    }

    private func isOpen(_ holder: any RouteHolding, _ how: String) {
        guard !state.hasWay else { return }
        note("\(how), network \(network.rawValue)")
        opened = .now
        change { ($0.hasWay, $0.routeFailures) = (true, nil) }
        watch(holder)
        seeToImage(over: holder)
    }

    /// The owner wants it now, whatever failed before.
    func image() {
        guard let holder, state.hasWay else { return }
        seeToImage(over: holder)
    }

    /// Without the image a way that is open leads to nobody. Its 20 MB are fetched on Wi-Fi only.
    private func seeToImage(over holder: any RouteHolding) {
        let before = imaging
        before?.cancel()
        imaging = Task {
            // two at once would be in each other's way
            await before?.value
            let isThere = await holder.hasImage()
            guard !Task.isCancelled else { return }
            if isThere == true { return change { $0.image = .ready } }
            // whether it is missing is not known if the phone does not say
            guard network == .wifi else { return change { $0.image = isThere == false ? .needsWiFi : nil } }
            var told: String?
            for pause in Self.betweenImages {
                try? await Task.sleep(for: pause)
                guard !Task.isCancelled else { return }
                change { $0.image = .loading }
                guard case let .failed(why) = await holder.seeToImage() else { return change { $0.image = .ready } }
                // whoever has left the Wi-Fi meanwhile has begun it anew
                guard !Task.isCancelled else { return }
                change { $0.image = .failed(why) }
                if why != told { note("Apple's image is missing: \(why)") }
                told = why
            }
        }
    }

    /// iOS may close it at home, where it can be opened again. Whoever notices only outside is too late.
    private func watch(_ holder: any RouteHolding) {
        watching?.cancel()
        watching = Task {
            let why = await holder.untilGone()
            guard !Task.isCancelled else { return }
            let held = ContinuousClock.now - opened
            note("gone after \(held.components.seconds) s, network \(network.rawValue): \(why)")
            losses = held > Self.timeToHold ? 0 : min(losses + 1, Self.afterLosses.count - 1)
            notBefore = .now + Self.afterLosses[losses]
            imaging?.cancel()
            change { $0.hasWay = false }
            open()
        }
    }

    private func change(_ how: (inout RouteWire.State) -> Void) {
        var new = state
        how(&new)
        guard new != state else { return }
        var previousWithNewDiagnostics = state
        previousWithNewDiagnostics.routeFailures = new.routeFailures
        state = new
        // The app checks the engine on a regular state update; diagnostics must only refresh the text.
        tell(new == previousWithNewDiagnostics ? .diagnostics : .state)
    }
}
