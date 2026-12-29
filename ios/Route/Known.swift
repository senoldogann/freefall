import Foundation
import Security

/// What the tunnel has to know as soon as iOS starts it, also while the app does not run.
enum Known {
    /// Its place in the owner's private network, from the last time.
    struct Place: Codable, Equatable {
        var address4: String
        var address6: String?
        /// The names of that network end with it.
        var suffix: String
    }

    private static let placeKey = "place"

    static var place: Place? {
        get { UserDefaults.standard.data(forKey: placeKey).flatMap { try? JSONDecoder().decode(Place.self, from: $0) } }
        set { UserDefaults.standard.set(try? JSONEncoder().encode(newValue), forKey: placeKey) }
    }

    private static let mountKey = "mountBegan"

    /// Set only while Apple's developer image is being mounted, which takes the most memory of all.
    static var mountBegan: Date? {
        get { UserDefaults.standard.object(forKey: mountKey) as? Date }
        set { UserDefaults.standard.set(newValue, forKey: mountKey) }
    }

    /// Who has seen to it that the tunnel is let in. The names are those of the Keychain; the Mac was there first.
    enum Introducer: String {
        case mac = "itself"
        case itself = "own"
    }

    /// Whoever has it can operate this phone from its network, so it never leaves it, not even in a backup.
    private static func item(by whom: Introducer) -> [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: "dev.freefall.introduction", kSecAttrAccount: whom.rawValue]
    }

    static func introduction(by whom: Introducer) -> Data? {
        var found: CFTypeRef?
        guard SecItemCopyMatching(item(by: whom).merging([kSecReturnData: true]) { $1 } as CFDictionary, &found) == errSecSuccess else { return nil }
        return found as? Data
    }

    /// Whether it was kept. The one before stays until then.
    static func keep(introduction: Data, by whom: Introducer) -> Bool {
        let value: [CFString: Any] = [kSecValueData: introduction, kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly]
        if SecItemUpdate(item(by: whom) as CFDictionary, value as CFDictionary) == errSecSuccess { return true }
        return SecItemAdd(item(by: whom).merging(value) { $1 } as CFDictionary, nil) == errSecSuccess
    }
}
