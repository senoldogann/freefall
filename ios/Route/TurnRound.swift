import Foundation

/// Turns round what is sent to the phone's own way in (`RouteProvider`). Every packet of the tunnel is looked at here.
enum TurnRound {
    /// The packet with its two IPv4 addresses exchanged, if it is TCP to 10.7.0.1. The checksums stay right, because they are sums and do
    /// not care about the order. Nil: it goes somewhere else, and nothing was copied for it.
    static func exchanged(_ packet: Data) -> Data? {
        packet.withUnsafeBytes { bytes -> Data? in
            guard let start = bytes.baseAddress, bytes.count >= 20, bytes[0] >> 4 == 4, bytes[9] == UInt8(IPPROTO_TCP),
                  bytes[16] == 10, bytes[17] == 7, bytes[18] == 0, bytes[19] == 1 else { return nil }
            var back = Data(bytes: start, count: bytes.count)
            // the two addresses lie side by side, so turning the eight bytes by half exchanges them
            back.withUnsafeMutableBytes { turned in
                let both = turned.loadUnaligned(fromByteOffset: 12, as: UInt64.self)
                turned.storeBytes(of: both << 32 | both >> 32, toByteOffset: 12, as: UInt64.self)
            }
            return back
        }
    }
}
