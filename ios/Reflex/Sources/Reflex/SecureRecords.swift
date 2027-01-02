import CryptoKit
import Foundation

/// One authenticated companion connection, owned by a single executor. References share their counters.
/// Start a fresh instance only after a new authenticated handshake with fresh challenges.
/// This pre-shared-key construction does not provide forward secrecy.
/// Rustls 0.23.49 supports resumption tickets but not an external PSK for the first handshake.
public final class SecureRecords {
    public enum Role: String { case app, mac }
    public enum Context: String { case entered, called }
    public enum Failure: Error, Equatable { case material, length, authentication, closed }

    /// So long a line may be (`MAX_PLAINTEXT` in mac/src/secure_records.rs). A longer one ends the connection.
    public static let maximum = 8 * 1024 * 1024
    private static let tagLength = 16
    private var active: (sending: Direction, receiving: Direction)?

    public init(role: Role, context: Context, pairKey: SymmetricKey, appNonce: Data, macNonce: Data) throws {
        guard pairKey.bitCount == 256, appNonce.count == 16, macNonce.count == 16 else { throw Failure.material }
        let salt = appNonce + macNonce
        let up = Direction("app-to-mac", context, pairKey, salt)
        let down = Direction("mac-to-app", context, pairKey, salt)
        switch role {
        case .app: active = (up, down)
        case .mac: active = (down, up)
        }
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
        mutating func exhausted() -> Bool {
            let (advanced, overflow) = next.addingReportingOverflow(1)
            guard !overflow else { return true }
            next = advanced
            return next == .max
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
            self.active = active.sending.exhausted() ? nil : active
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
            self.active = active.receiving.exhausted() ? nil : active
            return plain
        } catch { throw stop(.authentication) }
    }
}

private func networkBytes<T: FixedWidthInteger>(_ value: T) -> Data {
    withUnsafeBytes(of: value.bigEndian) { Data($0) }
}

public extension Data {
    /// Hex on the companion wire is always lowercase ASCII, with two digits per byte.
    var companionHex: String { map { String(format: "%02x", $0) }.joined() }

    init?(companionHex text: String, byteCount: Int) {
        let width = text.utf8.count
        guard width.isMultiple(of: 2), width / 2 == byteCount else { return nil }
        self.init(capacity: byteCount)
        var rest = text[...]
        while !rest.isEmpty {
            guard let byte = UInt8(rest.prefix(2), radix: 16) else { return nil }
            append(byte)
            rest = rest.dropFirst(2)
        }
        guard count == byteCount, companionHex == text else { return nil }
    }
}

/// Mutual proofs of the fresh challenges and the exact initial hello, before either side sends records.
public enum CompanionProof {
    public static let version = 1

    public static func digest(_ hello: Data) -> String {
        Data(SHA256.hash(data: hello)).companionHex
    }

    public static func freshNonce() -> String {
        SymmetricKey(size: .bits128).withUnsafeBytes { Data($0).companionHex }
    }

    public static func nonce(_ hex: String) throws -> Data {
        guard let bytes = Data(companionHex: hex, byteCount: 16) else { throw SecureRecords.Failure.material }
        return bytes
    }

    public static func make(key: SymmetricKey, role: SecureRecords.Role, context: SecureRecords.Context, app: String, mac: String, digest: String) throws -> String {
        let message = try transcript(role: role, context: context, app: app, mac: mac, digest: digest)
        return Data(HMAC<SHA256>.authenticationCode(for: message, using: key)).companionHex
    }

    public static func accepts(_ proof: String, key: SymmetricKey, role: SecureRecords.Role, context: SecureRecords.Context, app: String, mac: String, digest: String) throws -> Bool {
        guard let code = Data(companionHex: proof, byteCount: 32) else { return false }
        let message = try transcript(role: role, context: context, app: app, mac: mac, digest: digest)
        return HMAC<SHA256>.isValidAuthenticationCode(code, authenticating: message, using: key)
    }

    private static func transcript(role: SecureRecords.Role, context: SecureRecords.Context, app: String, mac: String, digest: String) throws -> Data {
        guard Data(companionHex: app, byteCount: 16) != nil, Data(companionHex: mac, byteCount: 16) != nil,
              Data(companionHex: digest, byteCount: 32) != nil else { throw SecureRecords.Failure.material }
        return Data("freefall/companion/v1/\(context.rawValue)/proof/\(role.rawValue):\(app):\(mac):\(digest)".utf8)
    }
}

/// Consumes the single bounded greeting and then authenticated records, keeping bytes across the transition.
/// Callbacks are synchronous: rejection or closure prevents delivery of any following record in the same chunk.
public final class CompanionReader {
    public static let greetingLimit = 4096
    private var records: SecureRecords?
    private var buffer = Data()
    private var frameLength: Int?
    private var isReady = false
    private var closed = false

    public init() {}

    public func close() {
        closed = true
        records = nil
        isReady = false
        frameLength = nil
        buffer = Data()
    }

    public func seal(_ data: Data) throws -> Data {
        guard !closed, isReady, let records else { throw SecureRecords.Failure.closed }
        do { return try records.seal(data) } catch { close(); throw error }
    }

    public func receive(_ data: Data, greeting: (Data) throws -> SecureRecords, ready: () throws -> Void, record: (Data) throws -> Void) throws {
        guard !closed else { throw SecureRecords.Failure.closed }
        var rest = data
        do {
            while !rest.isEmpty, !closed {
                if let records {
                    if frameLength == nil {
                        take(min(4 - buffer.count, rest.count), from: &rest)
                        guard buffer.count == 4 else { break }
                        frameLength = 4 + (try records.bodyLength(header: buffer))
                    }
                    guard let length = frameLength else { throw SecureRecords.Failure.length }
                    take(min(length - buffer.count, rest.count), from: &rest)
                    guard buffer.count == length else { break }
                    let frame = buffer
                    buffer = Data()
                    frameLength = nil
                    let payload = try records.open(frame)
                    if isReady {
                        try record(payload)
                    } else {
                        struct Ready: Decodable { let type: String }
                        guard try JSONDecoder().decode(Ready.self, from: payload).type == "ready" else { throw SecureRecords.Failure.authentication }
                        isReady = true
                        try ready()
                    }
                } else {
                    let end = rest.firstIndex(of: 10)
                    let length = end.map { rest.distance(from: rest.startIndex, to: $0) } ?? rest.count
                    guard length <= Self.greetingLimit - buffer.count else { throw SecureRecords.Failure.length }
                    take(length, from: &rest)
                    guard end != nil else { break }
                    let hello = buffer
                    buffer = Data()
                    rest = rest.dropFirst()
                    let proved = try greeting(hello)
                    guard !closed else { throw SecureRecords.Failure.closed }
                    records = proved
                }
            }
        } catch { close(); throw error }
    }

    /// Application messages can gain new kinds without changing record authentication.
    /// A failure tells the names of the fields that lead to it, never what stood there.
    public static func decodeApplication<Message: Decodable>(_ type: Message.Type, from data: Data, onFailure: (String) -> Void) -> Message? {
        do { return try JSONDecoder().decode(type, from: data) } catch {
            onFailure("\(place(of: error)) (\(data.count) bytes)")
            return nil
        }
    }

    private static func place(of error: any Error) -> String {
        let path: [any CodingKey] = switch error {
        case let DecodingError.keyNotFound(key, context): context.codingPath + [key]
        case let DecodingError.typeMismatch(_, context), let DecodingError.valueNotFound(_, context), let DecodingError.dataCorrupted(context): context.codingPath
        default: []
        }
        return path.map(\.stringValue).joined(separator: ".")
    }

    private func take(_ count: Int, from rest: inout Data) {
        buffer.append(rest.prefix(count))
        rest = rest.dropFirst(count)
    }
}
