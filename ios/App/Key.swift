import CryptoKit
import Foundation
import Security
import Reflex

/// What this app and the owner's Mac know and nobody else. Any app on the phone could knock at our door, only the Mac
/// can prove who it is.
struct Key {
    private let secret: SymmetricKey

    init?(hex: String) {
        guard hex.count == 64, let bytes = Data(hex: hex) else { return nil }
        secret = SymmetricKey(data: bytes)
    }

    func proof(of side: String, for nonce: String) -> String {
        Data(HMAC<SHA256>.authenticationCode(for: Data("\(side):\(nonce)".utf8), using: secret)).hex
    }

    func accepts(_ proof: String, of side: String, for nonce: String) -> Bool {
        guard let code = Data(hex: proof) else { return false }
        return HMAC<SHA256>.isValidAuthenticationCode(code, authenticating: Data("\(side):\(nonce)".utf8), using: secret)
    }

    /// The versioned greeting authenticates both challenges and the exact hello before opening the record layer.
    func protect(app: String, mac: String, digest: String, proof: String, context: SecureRecords.Context) throws -> (String, SecureRecords) {
        guard try CompanionProof.accepts(proof, key: secret, role: .mac, context: context, app: app, mac: mac, digest: digest) else {
            throw SecureRecords.Failure.authentication
        }
        let reply = try CompanionProof.make(key: secret, role: .app, context: context, app: app, mac: mac, digest: digest)
        let records = try SecureRecords(role: .app, context: context, pairKey: secret, appNonce: CompanionProof.nonce(app), macNonce: CompanionProof.nonce(mac))
        return (reply, records)
    }

    /// A key for one line only, made of what both sides have said there. Whoever only passes that on cannot make it.
    func seal(for use: String, _ own: String, _ theirs: String) -> SymmetricKey {
        SymmetricKey(data: HMAC<SHA256>.authenticationCode(for: Data("\(use):\(own):\(theirs)".utf8), using: secret))
    }

    static func nonce() -> String { SymmetricKey(size: .bits128).withUnsafeBytes { Data($0) }.hex }

    // MARK: Keychain

    private static var place: [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: "dev.freefall.key", kSecAttrAccount: "mac"]
    }

    static func load() -> Key? {
        var found: CFTypeRef?
        let query = place.merging([kSecReturnData: true]) { $1 }
        guard SecItemCopyMatching(query as CFDictionary, &found) == errSecSuccess, let data = found as? Data else { return nil }
        return Key(hex: data.hex)
    }

    func save() -> Bool {
        let bytes = secret.withUnsafeBytes { Data($0) }
        let updated = SecItemUpdate(Self.place as CFDictionary, [kSecValueData: bytes] as CFDictionary)
        if updated == errSecSuccess { return true }
        guard updated == errSecItemNotFound else { return false }
        // the double tap has to work while the phone is locked, too
        let item = Self.place.merging([kSecValueData: bytes, kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly]) { $1 }
        return SecItemAdd(item as CFDictionary, nil) == errSecSuccess
    }
}

extension Key: Equatable {}

extension Data {
    init?(hex: String) {
        guard hex.count.isMultiple(of: 2) else { return nil }
        self.init()
        var rest = Substring(hex)
        while !rest.isEmpty {
            guard let byte = UInt8(rest.prefix(2), radix: 16) else { return nil }
            append(byte)
            rest = rest.dropFirst(2)
        }
    }

    var hex: String { map { String(format: "%02x", $0) }.joined() }
}
