import Foundation
import FreefallTailnet
import Network
import NetworkExtension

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

    override func startTunnel(options: [String: NSObject]?, completionHandler: @escaping @Sendable ((any Error)?) -> Void) {
        let place = Known.place
        setTunnelNetworkSettings(Self.settings(for: place)) { [weak self] error in
            if error == nil { self?.isUp(at: place) }
            completionHandler(error)
        }
    }

    private func isUp(at place: Known.Place?) {
        turnAround()
        join()
        Task {
            await keeper.joined(place, login: nil, problem: nil)
            await keeper.begin(through: virtualInterface?.index)
        }
        paths.pathUpdateHandler = { [keeper] path in
            let interface = path.availableInterfaces.first
            if path.status == .satisfied, let interface { interface.name.withCString { tailnet_moved(UnsafeMutablePointer(mutating: $0)) } }
            let network: Keeper.Network = path.status != .satisfied ? .none : path.usesInterfaceType(.cellular) ? .mobile : .wifi
            Task { await keeper.moved(to: network) }
        }
        paths.start(queue: .global())
    }

    override func wake() { Task { await keeper.check() } }

    override func handleAppMessage(_ message: Data, completionHandler: ((Data?) -> Void)?) {
        nonisolated(unsafe) let answer = completionHandler
        let keeper = keeper
        Task {
            guard let wish = try? JSONDecoder().decode(RouteWire.Wish.self, from: message) else { answer?(nil); return }
            switch wish {
            case .state:
                await keeper.check()
                answer?(try? JSONEncoder().encode(await keeper.state))
            case .login:
                tailnet_login()
                answer?(Data())
            case let .introduce(record):
                await keeper.introduce(record)
                answer?(Data())
            case let .work(op): answer?(Data(await keeper.work(op).utf8))
            case .rest:
                await keeper.rest(in: .zero)
                answer?(Data())
            }
        }
    }

    /// The app may sleep. What it missed it asks for when it wakes.
    private static let tellApp: @Sendable () -> Void = {
        CFNotificationCenterPostNotification(CFNotificationCenterGetDarwinNotifyCenter(), CFNotificationName(RouteWire.changed as CFString), nil, nil, true)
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

    private func receive(_ packet: Data) {
        let family = packet.first.map { $0 >> 4 } == 6 ? AF_INET6 : AF_INET
        packetFlow.writePackets([packet], withProtocols: [NSNumber(value: family)])
    }

    // MARK: the private network

    /// As `Told` in `tailnet/node.go` writes it.
    private struct News: Decodable, Sendable {
        let state: String?, loginUrl: String?, addresses: [String]?, suffix: String?, failed: String?
    }

    private func join() {
        let dir = URL.applicationSupportDirectory.appending(path: "tailnet")
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        // never given back: the network talks to this tunnel for as long as the process lives
        let context = Unmanaged.passRetained(self).toOpaque()
        dir.path().withCString { dir in
            Self.hostname.withCString { name in
                tailnet_start(UnsafeMutablePointer(mutating: dir), UnsafeMutablePointer(mutating: name), { packet, length, context in
                    guard let packet, let context else { return }
                    Unmanaged<RouteProvider>.fromOpaque(context).takeUnretainedValue().receive(Data(bytes: packet, count: length))
                }, { line, context in
                    guard let line, let context else { return }
                    Unmanaged<RouteProvider>.fromOpaque(context).takeUnretainedValue().hear(String(cString: line))
                }, context)
            }
        }
    }

    private func hear(_ line: String) {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        guard let news = try? decoder.decode(News.self, from: Data(line.utf8)) else { return }
        Task { await take(news) }
    }

    private func take(_ news: News) async {
        let old = Known.place
        if let address = news.addresses?.first(where: { !$0.contains(":") }) {
            let new = Known.Place(address4: address, address6: news.addresses?.first { $0.contains(":") }, suffix: news.suffix ?? old?.suffix ?? "")
            if new != old {
                Known.place = new
                // everything that is open over the tunnel may break here, which happens once, when the owner lets this phone in
                try? await setTunnelNetworkSettings(Self.settings(for: new))
                await keeper.check()
            }
            await keeper.joined(new, login: nil, problem: nil)
        } else if let login = news.loginUrl.flatMap(URL.init(string:)) {
            await keeper.joined(nil, login: login, problem: nil)
        } else if news.state == "NeedsLogin" {
            await keeper.joined(nil, login: nil, problem: nil)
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
