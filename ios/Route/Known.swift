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

    /// Whoever has it can operate this phone from its network, so it never leaves it, not even in a backup.
    private static var item: [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: "dev.freefall.introduction", kSecAttrAccount: "itself"]
    }

    static func introduction() -> Data? {
        var found: CFTypeRef?
        guard SecItemCopyMatching(item.merging([kSecReturnData: true]) { $1 } as CFDictionary, &found) == errSecSuccess else { return nil }
        return found as? Data
    }

    static func keep(introduction: Data) {
        SecItemDelete(item as CFDictionary)
        SecItemAdd(item.merging([kSecValueData: introduction, kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly]) { $1 } as CFDictionary, nil)
    }
}
