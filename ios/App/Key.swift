import CryptoKit
import Foundation
import Security
import Reflex

enum MacPairing { case missing, paired, unavailable }

/// What this app and the owner's Mac know and nobody else. Any app on the phone could knock at our door, only the Mac
/// can prove who it is.
struct Key {
    private let secret: SymmetricKey

    init?(hex: String) {
        guard hex.utf8.count == 64, let bytes = Data(companionHex: hex.lowercased(), byteCount: 32) else { return nil }
        secret = SymmetricKey(data: bytes)
    }

    func accepts(_ proof: String, of side: String, for nonce: String) -> Bool {
        guard proof.utf8.count == 64, let code = Data(companionHex: proof.lowercased(), byteCount: 32) else { return false }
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

    static func nonce() -> String { CompanionProof.freshNonce() }

    // MARK: Keychain

    private static var place: [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: "dev.freefall.key", kSecAttrAccount: "mac"]
    }

    /// Before the first unlock the Keychain refuses, and that does not mean that there is no Mac.
    static func read() -> (key: Key?, pairing: MacPairing) {
        var found: CFTypeRef?
        let query = place.merging([kSecReturnData: true]) { $1 }
        let status = SecItemCopyMatching(query as CFDictionary, &found)
        if status == errSecItemNotFound { return (nil, .missing) }
        guard status == errSecSuccess, let data = found as? Data, let key = Key(hex: data.companionHex) else { return (nil, .unavailable) }
        return (key, .paired)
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
