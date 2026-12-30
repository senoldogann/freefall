import NetworkExtension
import Observation

/// Freefall's own tunnel (`ios/Route`), which reads and presses on this phone where the Mac cannot come in, and does the work of Tailscale's
/// app. The owner switches it on; iOS keeps it running from then on.
@MainActor
@Observable
final class OwnWay {
    enum Failure: LocalizedError {
        case refused, silent

        var errorDescription: String? {
            switch self {
            case .refused: localized("Tünel açılamadı. Yeniden açıp iOS sorarsa İzin Ver'i seç.")
            case .silent: localized("Tünelden yanıt alamadım. Tüneli kapatıp yeniden aç.")
            }
        }
    }

    private(set) var state = RouteWire.State()
    /// Whether iOS runs it.
    private(set) var isOn = false
    var isReady: Bool { isOn && state.hasWay }
    /// Whether something else than this tunnel, such as Tailscale's app, brings this phone and the Mac together.
    private(set) var hasOtherNetwork = false
    /// Why it is as it is. Nil until iOS has said so.
    private(set) var standing: Standing?

    enum Standing: String {
        case on
        case switchedOff = "switched off here"
        /// iOS runs one VPN at a time. Whoever enables another one has this one disabled, and nothing brings it back by itself.
        case replaced = "another VPN took its place"
        case notStarted = "not started"
        case neverSetUp = "never set up"

        /// `turnOff` takes away both, and another VPN only that it is enabled.
        init(isOn: Bool, isEnabled: Bool, isOnDemand: Bool) {
            self = isOn ? .on : isEnabled ? .notStarted : isOnDemand ? .replaced : .switchedOff
        }
    }

    @ObservationIgnored var onChange: () -> Void = {}
    /// Hears each new standing once.
    @ObservationIgnored var onStanding: (Standing) -> Void = { _ in }
    @ObservationIgnored private var manager: NETunnelProviderManager?
    /// What apps the phone has, as the engine writes them. It takes a while and changes seldom.
    @ObservationIgnored private var knownApps: String?
    @ObservationIgnored private var askingForApps: Task<String?, Never>?
    /// What the Mac told before there was a tunnel to tell it to.
    @ObservationIgnored private var record: Data?
    /// The address this tunnel had last. iOS takes it away some time after the tunnel was switched off.
    @ObservationIgnored private var ownAddress: String?

    /// Longer than anything the engine does.
    private static let patience = Duration.seconds(20)

    init() {
        let center = CFNotificationCenterGetDarwinNotifyCenter()
        // lives as long as the app does
        CFNotificationCenterAddObserver(center, Unmanaged.passUnretained(self).toOpaque(), { _, observer, _, _, _ in
            guard let observer else { return }
            let way = Unmanaged<OwnWay>.fromOpaque(observer).takeUnretainedValue()
            Task { @MainActor in way.look() }
        }, RouteWire.changed as CFString, nil, .deliverImmediately)
        CFNotificationCenterAddObserver(center, Unmanaged.passUnretained(self).toOpaque(), { _, observer, _, _, _ in
            guard let observer else { return }
            let way = Unmanaged<OwnWay>.fromOpaque(observer).takeUnretainedValue()
            Task { @MainActor in await way.refreshDiagnostics() }
        }, RouteWire.diagnosticsChanged as CFString, nil, .deliverImmediately)
        NotificationCenter.default.addObserver(forName: .NEVPNStatusDidChange, object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor in self?.look() }
        }
    }

    /// Finds out how things are. Call when the app comes to life.
    func look() { Task { await refresh() } }

    private func refresh() async {
        // without the tunnel in the app there is nothing to ask iOS for
        if manager == nil, Build.hasTunnel { manager = try? await NETunnelProviderManager.loadAllFromPreferences().first }
        let news = (try? await ask(.state)).flatMap { try? JSONDecoder().decode(RouteWire.State.self, from: $0) }
        // it may have ended while it was asked, and somebody else may have noticed that by now
        let isOn = manager?.connection.status == .connected
        let state = isOn ? news ?? self.state : RouteWire.State()
        ownAddress = news?.address ?? ownAddress
        // it is asked for again when iOS says that the tunnel is down
        let hasOtherNetwork = !isOn && PrivateNetwork.addresses.contains { $0 != ownAddress }
        if hasOtherNetwork != self.hasOtherNetwork { self.hasOtherNetwork = hasOtherNetwork }
        await findStanding()
        guard isOn != self.isOn || state != self.state else { return }
        (self.isOn, self.state) = (isOn, state)
        if isOn, let record {
            self.record = nil
            introduce(record, isCurrent: { true })
        }
        onChange()
    }

    private func findStanding() async {
        let new: Standing
        if let manager {
            // somebody else may have changed it since it was read
            guard (try? await manager.loadFromPreferences()) != nil else { return }
            // on its way it is neither
            guard ![.connecting, .reasserting, .disconnecting].contains(manager.connection.status) else { return }
            new = Standing(isOn: manager.connection.status == .connected, isEnabled: manager.isEnabled, isOnDemand: manager.isOnDemandEnabled)
        } else {
            guard Build.hasTunnel, let all = try? await NETunnelProviderManager.loadAllFromPreferences(), all.isEmpty else { return }
            new = .neverSetUp
        }
        guard new != standing else { return }
        standing = new
        onStanding(new)
    }

    private func refreshDiagnostics() async {
        guard let data = try? await ask(.diagnostics), let news = try? JSONDecoder().decode(RouteWire.State.self, from: data),
              isOn, manager?.connection.status == .connected else { return }
        var current = state
        current.routeFailures = news.routeFailures
        guard current == news, current != state else { return }
        state = current
    }

    // MARK: for the owner

    /// iOS asks him once. It switches the tunnel of any other app off, such as Tailscale's.
    func turnOn() async throws {
        let manager = try await NETunnelProviderManager.loadAllFromPreferences().first ?? NETunnelProviderManager()
        let way = NETunnelProviderProtocol()
        way.providerBundleIdentifier = Bundle.main.bundleIdentifier.map { "\($0).route" }
        way.serverAddress = localized("Bu iPhone")
        way.disconnectOnSleep = false
        manager.protocolConfiguration = way
        manager.localizedDescription = "Freefall"
        manager.isEnabled = true
        // on every network: outside it has to be there before a way can be opened, and iOS starts it again if it ended
        let always = NEOnDemandRuleConnect()
        always.interfaceTypeMatch = .any
        manager.onDemandRules = [always]
        manager.isOnDemandEnabled = true
        do { try await manager.saveToPreferences() } catch { throw Failure.refused }
        try await manager.loadFromPreferences()
        self.manager = manager
        try manager.connection.startVPNTunnel()
        for _ in 0..<200 where manager.connection.status != .connected { try await Task.sleep(for: .milliseconds(50)) }
        await refresh()
        guard isOn else { throw Failure.silent }
    }

    func turnOff() async throws {
        guard let manager else { return }
        // or iOS would start it again at once
        manager.isOnDemandEnabled = false
        manager.isEnabled = false
        try await manager.saveToPreferences()
        manager.connection.stopVPNTunnel()
        await refresh()
    }

    /// Asks for the page on which he lets this phone into his private network. It arrives in `state`.
    func askForLogin() async throws { _ = try await ask(.login) }

    /// Has the phone pair with itself, so that nobody has to bring what lets the tunnel in. The owner agrees in Settings.
    func invite() async throws { _ = try await ask(.invite) }

    /// Looks for Apple's image at once, and fetches it if it is missing.
    func seeToImage() async throws { _ = try await ask(.image) }

    // MARK: for the Mac

    func introduce(_ record: Data, isCurrent: @escaping @MainActor () -> Bool) {
        guard isCurrent() else { return }
        guard isOn else { return self.record = record }
        Task {
            guard isCurrent() else { return }
            _ = try? await ask(.introduce(record))
            guard isCurrent() else { return }
            await refresh()
        }
    }

    /// Lets the Mac have the screen reader.
    func rest() {
        guard isOn else { return }
        Task { _ = try? await ask(.rest) }
    }

    /// What became of the way into this phone since the last time, line by line.
    func diary() async -> [String] {
        guard isOn, let data = try? await ask(.diary) else { return [] }
        return (try? JSONDecoder().decode([String].self, from: data)) ?? []
    }

    /// Does one thing on the phone and returns what the engine says about it.
    func work(_ op: String) async -> String {
        guard let data = try? await ask(.work(op)), !data.isEmpty else { return #"{"kind":"ax_closed"}"# }
        let reply = String(decoding: data, as: UTF8.self)
        keepApps(from: reply)
        return reply
    }

    /// All apps of the phone as a JSON array. Nil if they cannot be told. Whoever asks meanwhile waits for the same answer: every word he says needs them.
    func apps() async -> String? {
        if let knownApps { return knownApps }
        let asking = askingForApps ?? Task {
            _ = await work(#"{"op":"apps"}"#)
            askingForApps = nil
            return knownApps
        }
        askingForApps = asking
        return await asking.value
    }

    /// The Mac asks for them, too, when it is told a name it does not know. Its next greeting must not bring the older list back.
    private func keepApps(from reply: String) {
        let head = #"{"kind":"apps","apps":"#
        guard reply.hasPrefix(head), reply.hasSuffix("}") else { return }
        knownApps = String(reply.dropFirst(head.count).dropLast())
    }

    /// iOS does not promise that a message is ever answered.
    private func ask(_ wish: RouteWire.Wish) async throws -> Data {
        guard let session = manager?.connection as? NETunnelProviderSession, session.status == .connected else { throw Failure.silent }
        let message = try JSONEncoder().encode(wish)
        return try await withCheckedThrowingContinuation { answer in
            let once = Once(answer)
            let limit = Task {
                try await Task.sleep(for: Self.patience)
                once.end(.failure(Failure.silent))
            }
            do {
                try session.sendProviderMessage(message) { data in
                    limit.cancel()
                    Task { @MainActor in once.end(data.map { .success($0) } ?? .failure(Failure.silent)) }
                }
            } catch {
                limit.cancel()
                once.end(.failure(error))
            }
        }
    }

    @MainActor
    private final class Once {
        private var answer: CheckedContinuation<Data, any Error>?
        init(_ answer: CheckedContinuation<Data, any Error>) { self.answer = answer }

        func end(_ result: Result<Data, any Error>) {
            answer?.resume(with: result)
            answer = nil
        }
    }
}
