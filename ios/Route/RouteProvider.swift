import NetworkExtension

/// Sends every packet back to where it came from, with its two addresses exchanged. iOS lets developer tools in that come over
/// a network, but not the phone itself. What the app sends to 10.7.0.1 comes back as if somebody else had sent it.
///
/// Nothing else goes through here: only that one address leads into this tunnel, and nothing leaves the phone.
///
/// Unchecked, because Apple does not say so of the class: it has nothing of its own that could change.
class RouteProvider: NEPacketTunnelProvider, @unchecked Sendable {
    /// As in `mac/src/alone.rs`.
    private static let itself = "10.7.0.1", caller = "10.7.0.2"

    override func startTunnel(options: [String: NSObject]?, completionHandler: @escaping @Sendable ((any Error)?) -> Void) {
        let settings = NEPacketTunnelNetworkSettings(tunnelRemoteAddress: Self.itself)
        let addresses = NEIPv4Settings(addresses: [Self.caller], subnetMasks: ["255.255.255.255"])
        addresses.includedRoutes = [NEIPv4Route(destinationAddress: Self.itself, subnetMask: "255.255.255.255")]
        settings.ipv4Settings = addresses
        settings.mtu = 1500
        setTunnelNetworkSettings(settings) { [weak self] error in
            if error == nil {
                self?.turnAround()
                self?.isThere()
            }
            completionHandler(error)
        }
    }

    /// The tunnel is up, so the phone can be reached through it.
    func isThere() {}

    private func turnAround() {
        packetFlow.readPackets { [weak self] packets, _ in
            guard let self else { return }
            let back = packets.compactMap(Self.exchanged)
            packetFlow.writePackets(back, withProtocols: Array(repeating: NSNumber(value: AF_INET), count: back.count))
            turnAround()
        }
    }

    /// The checksums stay right, because they are sums and do not care about the order. Anything but TCP to that address has no
    /// business here.
    static func exchanged(_ packet: Data) -> Data? {
        let bytes = [UInt8](packet)
        guard bytes.count >= 20, bytes[0] >> 4 == 4, bytes[9] == UInt8(IPPROTO_TCP), bytes[16..<20].elementsEqual([10, 7, 0, 1]) else { return nil }
        return Data(bytes[..<12] + bytes[16..<20] + bytes[12..<16] + bytes[20...])
    }
}
