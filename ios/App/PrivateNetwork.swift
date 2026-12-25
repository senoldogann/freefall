import Darwin

/// A network of its own that connects the owner's devices wherever they are, such as Tailscale's. Through it the Mac reaches
/// this phone away from home, too.
enum PrivateNetwork {
    /// This phone's address in it, if the owner uses one: 100.64.0.0 to 100.127.255.255 on an interface of a VPN.
    static var address: String? {
        var first: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&first) == 0 else { return nil }
        defer { freeifaddrs(first) }
        return sequence(first: first, next: { $0?.pointee.ifa_next }).lazy.compactMap { $0?.pointee }.compactMap(address).first
    }

    private static func address(of interface: ifaddrs) -> String? {
        guard String(cString: interface.ifa_name).hasPrefix("utun"), let socket = interface.ifa_addr, socket.pointee.sa_family == sa_family_t(AF_INET) else { return nil }
        let bytes = socket.withMemoryRebound(to: sockaddr_in.self, capacity: 1) { withUnsafeBytes(of: $0.pointee.sin_addr.s_addr, Array.init) }
        guard bytes[0] == 100, (64..<128).contains(bytes[1]) else { return nil }
        return bytes.map(String.init).joined(separator: ".")
    }
}
