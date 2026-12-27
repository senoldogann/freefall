import Darwin

/// A network of its own that connects the owner's devices wherever they are, such as Tailscale's. Through it the Mac reaches
/// this phone away from home, too.
enum PrivateNetwork {
    /// This phone's address in it, if the owner uses one: 100.64.0.0 to 100.127.255.255 on an interface of a VPN.
    static var address: String? { addresses.first }

    /// Every such address. Freefall's own tunnel has one, too.
    static var addresses: [String] {
        var first: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&first) == 0 else { return [] }
        defer { freeifaddrs(first) }
        return sequence(first: first, next: { $0?.pointee.ifa_next }).compactMap { $0?.pointee }.compactMap(address)
    }

    /// Rings at the Mac with a single packet. Its network brings the packet there from wherever this phone is, and nobody has to
    /// keep a connection open for it.
    static func ring(at address: String) {
        var there = sockaddr_in()
        (there.sin_len, there.sin_family, there.sin_port) = (UInt8(MemoryLayout<sockaddr_in>.size), sa_family_t(AF_INET), bell.bigEndian)
        guard reaches(address), inet_pton(AF_INET, address, &there.sin_addr) == 1 else { return }
        let door = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP)
        guard door >= 0 else { return }
        defer { close(door) }
        let word = Array("ring".utf8)
        _ = withUnsafePointer(to: &there) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { sendto(door, word, word.count, MSG_DONTWAIT, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) } }
    }

    /// The Mac listens here (`mac/src/bell.rs`).
    private static let bell: in_port_t = 47812

    private static func address(of interface: ifaddrs) -> String? {
        guard String(cString: interface.ifa_name).hasPrefix("utun"), let socket = interface.ifa_addr, socket.pointee.sa_family == sa_family_t(AF_INET) else { return nil }
        let address = socket.withMemoryRebound(to: sockaddr_in.self, capacity: 1) { $0.pointee.sin_addr }
        return isPrivate(address) ? bytes(of: address).map(String.init).joined(separator: ".") : nil
    }

    /// Whether this is an address inside such a network.
    static func reaches(_ address: String) -> Bool {
        var there = in_addr()
        return inet_pton(AF_INET, address, &there) == 1 && isPrivate(there)
    }

    private static func isPrivate(_ address: in_addr) -> Bool {
        let bytes = bytes(of: address)
        return bytes[0] == 100 && (64..<128).contains(bytes[1])
    }

    private static func bytes(of address: in_addr) -> [UInt8] { withUnsafeBytes(of: address.s_addr, Array.init) }
}
