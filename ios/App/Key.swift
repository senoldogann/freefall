import CryptoKit
import Foundation
import Security

enum MacPairing { case missing, paired, unavailable }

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

    /// A key for one line only, made of what both sides have said there. Whoever only passes that on cannot make it.
    func seal(for use: String, _ own: String, _ theirs: String) -> SymmetricKey {
        SymmetricKey(data: HMAC<SHA256>.authenticationCode(for: Data("\(use):\(own):\(theirs)".utf8), using: secret))
    }

    static func nonce() -> String { SymmetricKey(size: .bits128).withUnsafeBytes { Data($0) }.hex }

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
        guard status == errSecSuccess, let data = found as? Data, let key = Key(hex: data.hex) else { return (nil, .unavailable) }
        return (key, .paired)
    }

    func save() -> Bool {
        let bytes = secret.withUnsafeBytes { Data($0) }
        SecItemDelete(Self.place as CFDictionary)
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
