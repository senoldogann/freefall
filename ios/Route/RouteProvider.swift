import Foundation
import FreefallTailnet
import Network
import NetworkExtension
import Synchronization

/// The tunnel of Freefall, which does two things, because iOS runs only one at a time.
///
/// What is sent to 10.7.0.1 comes back with its two addresses exchanged, as if somebody else had sent it: iOS lets developer tools in that
/// come over a network, but not the phone itself. That way is held here (`Keeper`) and not in the app, because iOS puts the app to sleep.
///
/// What is sent into the owner's private network goes there, as with Tailscale's own app, which iOS switches off meanwhile (`tailnet/`).
/// Everything else never comes here.
///
/// Unchecked, because Apple does not say so of the class: what it has of its own does not change.
final class RouteProvider: NEPacketTunnelProvider, @unchecked Sendable {
    /// As in `mac/src/alone.rs`.
    private static let itself = "10.7.0.1", caller = "10.7.0.2"
    private static let hostname = "freefall-phone"

    private let keeper = Keeper(tell: RouteProvider.tellApp)
    private let paths = NWPathMonitor(prohibitedInterfaceTypes: [.other, .loopback])
    /// What the private network says, taken in the order in which it came.
    private let (news, hear) = AsyncStream<News>.makeStream()
    /// The networks the phone was in, in their order, too: the last one counts.
    private let (networks, enter) = AsyncStream<Keeper.Network>.makeStream()
    /// When the phone fell asleep.
    private let asleep = Mutex<Date?>(nil)
    /// The sleeps that the diary has not heard of yet.
    private let naps = Mutex(Naps.none)
    /// Whoever sleeps for longer has lost what was open to the outside, as Tailscale's own app takes it.
    private static let longSleep: TimeInterval = 600

    override func startTunnel(options: [String: NSObject]?, completionHandler: @escaping @Sendable ((any Error)?) -> Void) {
        let place = Known.place
        setTunnelNetworkSettings(Self.settings(for: place)) { [weak self] error in
            if error == nil { self?.isUp(at: place) }
            completionHandler(error)
        }
    }

    private func isUp(at place: Known.Place?) {
        LastWords.listen()
        Diary.note("started")
        turnAround()
        join()
        Task {
            await keeper.joined(place, login: nil, problem: nil)
            await keeper.begin(through: virtualInterface?.index)
            for await one in news { await take(one) }
        }
        paths.pathUpdateHandler = { [enter] path in
            Self.tellNetwork(of: path)
            enter.yield(path.status != .satisfied ? .none : path.usesInterfaceType(.cellular) ? .mobile : .wifi)
        }
        paths.start(queue: DispatchQueue(label: "dev.freefall.route.paths"))
        Task { for await network in networks { await keeper.moved(to: network) } }
    }

    private static func tellNetwork(of path: NWPath) {
        guard path.status == .satisfied, let interface = path.availableInterfaces.first else { return }
        interface.name.withCString { tailnet_moved(UnsafeMutablePointer(mutating: $0)) }
    }

    /// What the private network and the engine hold belongs to this process and to this tunnel, so all of it ends together. iOS starts
    /// another one when the tunnel is wanted again.
    override func stopTunnel(with reason: NEProviderStopReason, completionHandler: @escaping () -> Void) {
        Diary.note("stopped by iOS, reason \(reason.rawValue)")
        // it was not the memory that ended it
        Known.mountBegan = nil
        paths.cancel()
        completionHandler()
        exit(0)
    }

    override func sleep(completionHandler: @escaping () -> Void) {
        asleep.withLock { $0 = .now }
        completionHandler()
    }

    override func wake() {
        Task { await keeper.check() }
        let since = asleep.withLock { $0.take() }
        guard let slept = since.map({ Date.now.timeIntervalSince($0) }) else { return }
        noteNap(of: slept)
        if slept > Self.longSleep { Self.tellNetwork(of: paths.currentPath) }
    }

    private func noteNap(of slept: TimeInterval) {
        let line = naps.withLock { naps in
            let all = naps.with(slept)
            naps = all.line == nil ? all : .none
            return all.line
        }
        if let line { Diary.note(line) }
    }

    override func handleAppMessage(_ message: Data, completionHandler: ((Data?) -> Void)?) {
        nonisolated(unsafe) let answer = completionHandler
        let keeper = keeper
        Task {
            guard let wish = try? JSONDecoder().decode(RouteWire.Wish.self, from: message) else { answer?(nil); return }
            switch wish {
            case .state:
                await keeper.check()
                answer?(try? JSONEncoder().encode(await keeper.state))
            case .diagnostics:
                answer?(try? JSONEncoder().encode(await keeper.state))
            case .login:
                tailnet_login()
                answer?(Data())
            case let .introduce(record):
                await keeper.introduce(record)
                answer?(Data())
            case .invite:
                await keeper.invite()
                answer?(Data())
            case .image:
                await keeper.image()
                answer?(Data())
            case let .work(op): answer?(Data(await keeper.work(op).utf8))
            case .diary: answer?(try? JSONEncoder().encode(Diary.take()))
            case .rest:
                await keeper.rest(in: .zero)
                answer?(Data())
            }
        }
    }

    /// The app may sleep. What it missed it asks for when it wakes.
    private static let tellApp: @Sendable (Keeper.Update) -> Void = { update in
        let name = switch update {
        case .state: RouteWire.changed
        case .diagnostics: RouteWire.diagnosticsChanged
        }
        CFNotificationCenterPostNotification(CFNotificationCenterGetDarwinNotifyCenter(), CFNotificationName(name as CFString), nil, nil, true)
    }

    // MARK: packets

    private func turnAround() {
        packetFlow.readPackets { [weak self] packets, _ in
            guard let self else { return }
            var back: [Data] = []
            for packet in packets {
                if let exchanged = Self.exchanged(packet) { back.append(exchanged) } else { Self.send(packet) }
            }
            if !back.isEmpty { packetFlow.writePackets(back, withProtocols: Array(repeating: NSNumber(value: AF_INET), count: back.count)) }
            turnAround()
        }
    }

    private static func send(_ packet: Data) {
        packet.withUnsafeBytes { bytes in
            guard let start = bytes.baseAddress else { return }
            tailnet_out(UnsafeMutableRawPointer(mutating: start), bytes.count)
        }
    }

    /// The checksums stay right, because they are sums and do not care about the order. Nil: it goes somewhere else.
    static func exchanged(_ packet: Data) -> Data? {
        let bytes = [UInt8](packet)
        guard bytes.count >= 20, bytes[0] >> 4 == 4, bytes[9] == UInt8(IPPROTO_TCP), bytes[16..<20].elementsEqual([10, 7, 0, 1]) else { return nil }
        return Data(bytes[..<12] + bytes[16..<20] + bytes[12..<16] + bytes[20...])
    }

    /// Comes on a thread of Go, which has no autorelease pool, and Apple's library leaves every packet in one. Without this one the tunnel grew by
    /// 28 MB while 19 MB came in, and iOS ended it at 50 MB (2026-12-26).
    private func receive(_ packet: UnsafeRawPointer, _ length: Int) {
        guard Pressure.takes(length) else { return }
        autoreleasepool {
            let family = packet.load(as: UInt8.self) >> 4 == 6 ? AF_INET6 : AF_INET
            packetFlow.writePackets([Data(bytes: packet, count: length)], withProtocols: [NSNumber(value: family)])
        }
    }

    // MARK: the private network

    /// As `Told` in `tailnet/node.go` writes it.
    private struct News: Decodable, Sendable {
        let state: String?, loginUrl: String?, addresses: [String]?, suffix: String?, failed: String?

        init?(_ line: String) {
            let decoder = JSONDecoder()
            decoder.keyDecodingStrategy = .convertFromSnakeCase
            guard let news = try? decoder.decode(Self.self, from: Data(line.utf8)) else { return nil }
            self = news
        }
    }

    private func join() {
        var dir = URL.applicationSupportDirectory.appending(path: "tailnet")
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        // the key of this phone in the network is in there
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        do {
            try dir.setResourceValues(values)
        } catch {
            let failure = error as NSError
            Diary.note("the network state could not be excluded from backup: \(failure.domain) \(failure.code)")
        }
        // never given back: the network talks to this tunnel for as long as the process lives
        let context = Unmanaged.passRetained(self).toOpaque()
        dir.path(percentEncoded: false).withCString { dir in
            Self.hostname.withCString { name in
                tailnet_start(UnsafeMutablePointer(mutating: dir), UnsafeMutablePointer(mutating: name), { packet, length, context in
                    guard let packet, let context else { return }
                    Unmanaged<RouteProvider>.fromOpaque(context).takeUnretainedValue().receive(packet, length)
                }, { line, context in
                    guard let line, let context else { return }
                    if let news = News(String(cString: line)) { Unmanaged<RouteProvider>.fromOpaque(context).takeUnretainedValue().hear.yield(news) }
                }, context)
            }
        }
    }

    private func take(_ news: News) async {
        let old = Known.place
        if let address = news.addresses?.first(where: { !$0.contains(":") }) {
            let new = Known.Place(address4: address, address6: news.addresses?.first { $0.contains(":") }, suffix: news.suffix ?? old?.suffix ?? "")
            if new != old {
                Known.place = new
                // with another address everything that is open over the tunnel breaks, which happens once, when the owner lets this phone in
                try? await setTunnelNetworkSettings(Self.settings(for: new))
                if new.address4 != old?.address4 ?? Self.caller { await keeper.renew() }
            }
            await keeper.joined(new, login: nil, problem: nil)
        } else if let login = news.loginUrl.flatMap(URL.init(string:)) {
            await keeper.joined(nil, login: login, problem: nil)
        } else if news.state == "NeedsLogin" {
            await keeper.joined(nil, login: nil, problem: nil)
        } else if news.state == "NeedsMachineAuth" {
            await keeper.joined(nil, login: nil, problem: String(localized: "Tailscale'in yönetim sayfasında bu telefonu onaylaman gerekiyor."))
        } else if let failed = news.failed {
            await keeper.joined(old, login: nil, problem: failed)
        }
    }

    /// One address only: iOS would write the first one on everything that goes through here, and the private network lets in nobody but its own.
    private static func settings(for place: Known.Place?) -> NEPacketTunnelNetworkSettings {
        let settings = NEPacketTunnelNetworkSettings(tunnelRemoteAddress: itself)
        let ipv4 = NEIPv4Settings(addresses: [place?.address4 ?? caller], subnetMasks: ["255.255.255.255"])
        ipv4.includedRoutes = [NEIPv4Route(destinationAddress: itself, subnetMask: "255.255.255.255")]
        if let place {
            ipv4.includedRoutes?.append(NEIPv4Route(destinationAddress: "100.64.0.0", subnetMask: "255.192.0.0"))
            if let address = place.address6 {
                let ipv6 = NEIPv6Settings(addresses: [address], networkPrefixLengths: [128])
                ipv6.includedRoutes = [NEIPv6Route(destinationAddress: "fd7a:115c:a1e0::", networkPrefixLength: 48)]
                settings.ipv6Settings = ipv6
            }
            if !place.suffix.isEmpty {
                // only the names of that network are asked for there
                let names = NEDNSSettings(servers: ["100.100.100.100"])
                names.matchDomains = [place.suffix]
                settings.dnsSettings = names
            }
        }
        settings.ipv4Settings = ipv4
        settings.mtu = 1280
        return settings
    }
}
