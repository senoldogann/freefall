import CryptoKit
import Foundation

/// One authenticated companion connection, owned by a single executor. References share their counters.
/// Start a fresh instance only after a new authenticated handshake with fresh challenges.
/// This pre-shared-key construction does not provide forward secrecy.
public final class SecureRecords {
    public enum Role { case app, mac }
    public enum Context: String { case entered, called }
    public enum Failure: Error, Equatable { case material, length, authentication, closed }

    private static let maximum = 8 * 1024 * 1024
    private static let tagLength = 16
    private let recordLimit: UInt64
    private var active: (sending: Direction, receiving: Direction)?

    public convenience init(role: Role, context: Context, pairKey: SymmetricKey, appNonce: Data, macNonce: Data) throws {
        try self.init(role: role, context: context, pairKey: pairKey, appNonce: appNonce, macNonce: macNonce, recordLimit: .max)
    }

    /// A smaller record limit can only close the connection sooner; neither counter can be set or rewound.
    init(role: Role, context: Context, pairKey: SymmetricKey, appNonce: Data, macNonce: Data, recordLimit: UInt64) throws {
        guard pairKey.bitCount == 256, appNonce.count == 16, macNonce.count == 16, recordLimit > 0 else { throw Failure.material }
        let salt = appNonce + macNonce
        let up = Direction("app-to-mac", context, pairKey, salt)
        let down = Direction("mac-to-app", context, pairKey, salt)
        switch role {
        case .app: active = (up, down)
        case .mac: active = (down, up)
        }
        self.recordLimit = recordLimit
    }

    private struct Direction {
        let key: SymmetricKey
        let aadPrefix: Data
        var next: UInt64 = 0

        init(_ direction: String, _ context: Context, _ pairKey: SymmetricKey, _ salt: Data) {
            let info = Data("freefall/companion/v1/\(context.rawValue)/\(direction)".utf8)
            key = HKDF<SHA256>.deriveKey(inputKeyMaterial: pairKey, salt: salt, info: info, outputByteCount: 32)
            aadPrefix = info + Data([0])
        }

        func parameters(_ header: Data) throws -> (ChaChaPoly.Nonce, Data) {
            let sequence = networkBytes(next)
            let nonce = try ChaChaPoly.Nonce(data: Data(repeating: 0, count: 4) + sequence)
            return (nonce, aadPrefix + sequence + header)
        }

        /// The last permitted record succeeds, but reaching the reserved ceiling retires the session.
        mutating func exhausted(at limit: UInt64) -> Bool {
            next += 1
            return next == limit
        }
    }

    private func stop(_ reason: Failure) -> Failure {
        active = nil
        return reason
    }

    /// Check exactly four bytes before reading or reserving space for the body. Framing errors are terminal.
    public func bodyLength(header: Data) throws -> Int {
        guard active != nil else { throw Failure.closed }
        guard header.count == 4 else { throw stop(.length) }
        let length = header.reduce(0) { ($0 << 8) | Int($1) }
        guard (Self.tagLength...(Self.maximum + Self.tagLength)).contains(length) else { throw stop(.length) }
        return length
    }

    public func seal(_ plaintext: Data) throws -> Data {
        guard var active else { throw Failure.closed }
        guard plaintext.count <= Self.maximum else { throw stop(.length) }
        let length = plaintext.count + Self.tagLength
        let header = networkBytes(UInt32(length))
        do {
            let (nonce, aad) = try active.sending.parameters(header)
            let box = try ChaChaPoly.seal(plaintext, using: active.sending.key, nonce: nonce, authenticating: aad)
            var frame = header
            frame.reserveCapacity(4 + length)
            frame.append(box.ciphertext)
            frame.append(box.tag)
            self.active = active.sending.exhausted(at: recordLimit) ? nil : active
            return frame
        } catch { throw stop(.authentication) }
    }

    /// One complete frame, not a byte stream. No plaintext is returned before the tag has been checked.
    public func open(_ frame: Data) throws -> Data {
        guard var active else { throw Failure.closed }
        let header = frame.prefix(4)
        let length = try bodyLength(header: header)
        guard frame.count - 4 == length else { throw stop(.length) }
        do {
            let (nonce, aad) = try active.receiving.parameters(header)
            let box = try ChaChaPoly.SealedBox(nonce: nonce, ciphertext: frame.dropFirst(4).dropLast(Self.tagLength), tag: frame.suffix(Self.tagLength))
            let plain = try ChaChaPoly.open(box, using: active.receiving.key, authenticating: aad)
            self.active = active.receiving.exhausted(at: recordLimit) ? nil : active
            return plain
        } catch { throw stop(.authentication) }
    }
}

private func networkBytes<T: FixedWidthInteger>(_ value: T) -> Data {
    withUnsafeBytes(of: value.bigEndian) { Data($0) }
}
