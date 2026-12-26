import FreefallEngine
import Foundation
import Network
import NetworkExtension
import Observation
import Security

/// Reaches this iPhone's own developer services through a split-tunnel packet reflector (`ios/Route`, 10.7.0.2 <-> 10.7.0.1).
/// Only 10.7.0.1/32 goes through the tunnel; all internet traffic (5G / Wi-Fi) stays untouched.
@MainActor
@Observable
final class Alone {
    static let shared = Alone()

    enum Failure: LocalizedError {
        case unknown
        case shut(NEVPNStatus)
        case refused(String)

        var errorDescription: String? {
            switch self {
            case .unknown: "Telefonun yerel anahtarı henüz gelmedi. Freefall'ı bir kez Mac bağlıyken aç."
            case let .shut(status): "Yerel tünel açılamadı (\(status.rawValue))."
            case let .refused(reason): "Telefon yerel bağlantıyı kabul etmedi: \(reason)"
            }
        }
    }

    private static let timeToOpen = Duration.seconds(10)
    private static let portKey = "localRemotePairingPort"
    private static let defaultPort: UInt16 = 49152

    private(set) var isLocalReady = false
    /// Raw JSON array of installed `[App]` fetched from the phone once local control connects.
    @ObservationIgnored private(set) var appsJSON: Data?
    /// Fired whenever `isLocalReady` changes so `Assistant` can notify the Mac immediately.
    @ObservationIgnored var onStateChange: (Bool, Data?) -> Void = { _, _ in }

    private init() {}

    /// Ensures the `FreefallRoute` packet tunnel VPN is active. iOS asks the owner once the first time.
    func openTunnel() async throws {
        let manager = try await NETunnelProviderManager.loadAllFromPreferences().first ?? NETunnelProviderManager()
        let way = NETunnelProviderProtocol()
        way.providerBundleIdentifier = "dev.freefall.app.route"
        way.serverAddress = "Bu iPhone"
        manager.protocolConfiguration = way
        manager.localizedDescription = "Freefall"
        manager.isEnabled = true
        try await manager.saveToPreferences()
        try await manager.loadFromPreferences()
        if manager.connection.status != .connected {
            try manager.connection.startVPNTunnel()
            let start = ContinuousClock.now
            while manager.connection.status != .connected {
                guard ContinuousClock.now - start < Self.timeToOpen else { throw Failure.shut(manager.connection.status) }
                try await Task.sleep(for: .milliseconds(20))
            }
        }
    }

    /// Stops the `FreefallRoute` packet tunnel and disconnects local control so another VPN (like Tailscale) can take over.
    func closeTunnel() async throws {
        disconnectLocal()
        for manager in try await NETunnelProviderManager.loadAllFromPreferences() {
            manager.connection.stopVPNTunnel()
            manager.isEnabled = false
            try await manager.saveToPreferences()
        }
    }

    /// Connects the embedded Rust `freefall-engine` to this phone's own RemotePairing daemon over 10.7.0.1.
    /// Keeps the session alive for instant (~20 ms) screen reading, tapping, typing and abilities.
    func connectLocal() async throws {
        if isLocalReady, await Task.detached(operation: { freefall_engine_is_alive() }).value {
            return
        }
        guard let record = Introduction.load() else { throw Failure.unknown }
        let ports = await candidatePorts()
        var lastError = "bilinmeyen hata"
        for port in ports {
            let (ok, error) = await Task.detached { Self.connectEngine(record: record, port: port) }.value
            if ok {
                UserDefaults.standard.set(Int(port), forKey: Self.portKey)
                let appsReply = await execute(opJSON: #"{"op":"apps"}"#)
                appsJSON = Self.extractAppsJSON(from: appsReply)
                isLocalReady = true
                onStateChange(true, appsJSON)
                return
            }
            if !error.isEmpty { lastError = error }
        }
        isLocalReady = false
        onStateChange(false, nil)
        throw Failure.refused(lastError)
    }

    /// Releases the local RemotePairing / accessibility session cleanly (e.g. when the Mac connects directly over USB/Wi-Fi).
    func disconnectLocal() {
        let wasReady = isLocalReady
        isLocalReady = false
        appsJSON = nil
        Task.detached { freefall_engine_disconnect() }
        if wasReady { onStateChange(false, nil) }
    }

    /// Executes one raw `BridgeOp` JSON on the local Rust engine and returns the raw `BridgeReply` JSON.
    func execute(opJSON: String) async -> String {
        let reply = await withCheckedContinuation { (continuation: CheckedContinuation<String, Never>) in
            final class Box: @unchecked Sendable {
                let continuation: CheckedContinuation<String, Never>
                init(_ continuation: CheckedContinuation<String, Never>) { self.continuation = continuation }
            }
            let ptr = Unmanaged.passRetained(Box(continuation)).toOpaque()
            opJSON.withCString { cstr in
                freefall_engine_exec(cstr, { replyPtr, ctx in
                    guard let ctx else { return }
                    let box = Unmanaged<Box>.fromOpaque(ctx).takeRetainedValue()
                    let text = replyPtr.map { String(cString: $0) } ?? #"{"kind":"error","text":"empty"}"#
                    box.continuation.resume(returning: text)
                }, ptr)
            }
        }
        if reply.contains(#""kind":"ax_closed""#), !(await Task.detached(operation: { freefall_engine_is_alive() }).value) {
            isLocalReady = false
            onStateChange(false, nil)
        }
        return reply
    }

    /// Candidate RemotePairing ports in priority order: Bonjour on `lo0`, cached port from this boot, then 49152.
    private func candidatePorts() async -> [UInt16] {
        var list: [UInt16] = []
        if let discovered = await discoverLoopbackPort() { list.append(discovered) }
        let cached = UInt16(clamping: UserDefaults.standard.integer(forKey: Self.portKey))
        if cached >= 1024, !list.contains(cached) { list.append(cached) }
        if !list.contains(Self.defaultPort) { list.append(Self.defaultPort) }
        return list
    }

    /// Looks up `_remotepairing._tcp` on the phone's loopback interface (`lo0`) within 300 ms.
    private func discoverLoopbackPort() async -> UInt16? {
        await withCheckedContinuation { continuation in
            final class Finder: @unchecked Sendable {
                private let lock = NSLock()
                private var finished = false
                private var browser: NWBrowser?
                private var connections: [NWConnection] = []
                private let done: (UInt16?) -> Void

                init(done: @escaping (UInt16?) -> Void) { self.done = done }

                func start() {
                    let params = NWParameters.tcp
                    params.requiredInterfaceType = .loopback
                    let browser = NWBrowser(for: .bonjour(type: "_remotepairing._tcp", domain: "local."), using: params)
                    self.browser = browser
                    browser.browseResultsChangedHandler = { [weak self] results, _ in
                        guard let self, let first = results.first else { return }
                        self.resolve(first.endpoint)
                    }
                    browser.start(queue: .global(qos: .userInitiated))
                    DispatchQueue.global().asyncAfter(deadline: .now() + .milliseconds(300)) { [weak self] in
                        self?.finish(nil)
                    }
                }

                private func resolve(_ endpoint: NWEndpoint) {
                    let conn = NWConnection(to: endpoint, using: .tcp)
                    lock.lock()
                    connections.append(conn)
                    lock.unlock()
                    conn.stateUpdateHandler = { [weak self, weak conn] state in
                        guard let self, let conn else { return }
                        if case .ready = state,
                           let remote = conn.currentPath?.remoteEndpoint,
                           case let .hostPort(_, port) = remote
                        {
                            self.finish(port.rawValue)
                        }
                    }
                    conn.start(queue: .global(qos: .userInitiated))
                }

                private func finish(_ port: UInt16?) {
                    lock.lock()
                    guard !finished else {
                        lock.unlock()
                        return
                    }
                    finished = true
                    let b = browser
                    let conns = connections
                    browser = nil
                    connections = []
                    lock.unlock()
                    b?.cancel()
                    conns.forEach { $0.cancel() }
                    done(port)
                }
            }
            let finder = Finder { continuation.resume(returning: $0) }
            finder.start()
        }
    }

    private nonisolated static func connectEngine(record: Data, port: UInt16) -> (Bool, String) {
        final class ErrorCapture: @unchecked Sendable {
            var message = ""
        }
        let capture = ErrorCapture()
        let ok = withExtendedLifetime(capture) {
            let ctx = Unmanaged.passUnretained(capture).toOpaque()
            return record.withUnsafeBytes { bytes in
                freefall_engine_connect(bytes.baseAddress?.assumingMemoryBound(to: UInt8.self), bytes.count, port, { line, ctx in
                    guard let line, let ctx else { return }
                    Unmanaged<ErrorCapture>.fromOpaque(ctx).takeUnretainedValue().message = String(cString: line)
                }, ctx)
            }
        }
        return (ok, capture.message)
    }

    /// Extracts the raw JSON array under `"apps"` from a `BridgeReply::Apps` payload.
    private static func extractAppsJSON(from reply: String) -> Data? {
        guard let data = reply.data(using: .utf8),
              let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let apps = obj["apps"]
        else { return nil }
        return try? JSONSerialization.data(withJSONObject: apps)
    }

    #if DEBUG
    /// Goes the whole way once and tells how far it got and how long it took.
    static func rehearse(tell: @escaping @Sendable (String) -> Void) async {
        do {
            guard let record = Introduction.load() else { throw Failure.unknown }
            let start = ContinuousClock.now
            try await shared.openTunnel()
            tell("alone: the tunnel is there after \(ContinuousClock.now - start)")
            let port = await shared.candidatePorts().first ?? defaultPort
            await Task.detached { attempt(record, port: port, tell: tell) }.value
        } catch {
            tell("alone: \(error.localizedDescription)")
        }
    }

    private nonisolated static func attempt(_ record: Data, port: UInt16, tell: @escaping @Sendable (String) -> Void) {
        final class Listener: Sendable {
            let tell: @Sendable (String) -> Void
            init(_ tell: @escaping @Sendable (String) -> Void) { self.tell = tell }
        }
        let listener = Listener(tell)
        withExtendedLifetime(listener) {
            let context = Unmanaged.passUnretained(listener).toOpaque()
            _ = record.withUnsafeBytes { bytes in
                freefall_engine_try(bytes.baseAddress?.assumingMemoryBound(to: UInt8.self), bytes.count, port, { line, context in
                    guard let line, let context else { return }
                    Unmanaged<Listener>.fromOpaque(context).takeUnretainedValue().tell("alone: " + String(cString: line))
                }, context)
            }
        }
    }
    #endif
}

/// What this phone knows itself by when it calls itself. Whoever has it can operate this phone from its network, so it never
/// leaves the phone, not even in a backup.
enum Introduction {
    private static var place: [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: "dev.freefall.introduction", kSecAttrAccount: "itself"]
    }

    static func load() -> Data? {
        var found: CFTypeRef?
        guard SecItemCopyMatching(place.merging([kSecReturnData: true]) { $1 } as CFDictionary, &found) == errSecSuccess else { return nil }
        return found as? Data
    }

    @discardableResult
    static func keep(_ record: Data) -> Bool {
        SecItemDelete(place as CFDictionary)
        let item = place.merging([kSecValueData: record, kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly]) { $1 }
        return SecItemAdd(item as CFDictionary, nil) == errSecSuccess
    }
}
