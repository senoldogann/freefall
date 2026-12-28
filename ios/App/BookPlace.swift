import Foundation
import Security

/// Where the agent inside this app writes down what it does, and what that is sealed with. Without it nothing is done there that must not happen
/// twice.
struct BookPlace: Equatable {
    enum Trouble: Error, Equatable {
        /// Nobody has unlocked the phone since it started, or the Keychain refuses for another reason. The key may be there all the same, and a new one
        /// in its place would cost everything that is written.
        case keyRefused(OSStatus)
        /// What stands there is no key of ours.
        case keyUnreadable
        case noRandomness(OSStatus)
        case noFolder(String)
    }

    /// One entry of the Keychain.
    struct Entry {
        let read: () -> (status: OSStatus, content: Data?)
        let add: (Data) -> OSStatus
    }

    let folder: URL
    let key: Data

    /// The place, made up only if there has never been one.
    static func open(folder: URL, entry: Entry) throws(Trouble) -> BookPlace {
        try prepare(folder)
        let found = entry.read()
        switch found.status {
        case errSecSuccess:
            guard let key = found.content, key.count == length else { throw .keyUnreadable }
            return BookPlace(folder: folder, key: key)
        case errSecItemNotFound:
            let key = try random()
            let added = entry.add(key)
            guard added == errSecSuccess else { throw .keyRefused(added) }
            return BookPlace(folder: folder, key: key)
        case let status:
            throw .keyRefused(status)
        }
    }

    /// The files are readable while the phone is locked, but not before it was unlocked once, and they are in no backup: the key is in none either.
    private static func prepare(_ folder: URL) throws(Trouble) {
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            try FileManager.default.setAttributes([.protectionKey: FileProtectionType.completeUntilFirstUserAuthentication], ofItemAtPath: folder.path)
            var values = URLResourceValues(), place = folder
            values.isExcludedFromBackup = true
            try place.setResourceValues(values)
        } catch {
            throw .noFolder((error as NSError).domain + " \((error as NSError).code)")
        }
    }

    private static func random() throws(Trouble) -> Data {
        var bytes = [UInt8](repeating: 0, count: length)
        let made = SecRandomCopyBytes(kSecRandomDefault, length, &bytes)
        guard made == errSecSuccess else { throw .noRandomness(made) }
        return Data(bytes)
    }

    private static let length = 32
}

extension BookPlace.Entry {
    /// On this phone only. Requests come while it is locked, too.
    static var keychain: Self {
        let place: [CFString: Any] = [kSecClass: kSecClassGenericPassword, kSecAttrService: "dev.freefall.book", kSecAttrAccount: "agent"]
        return Self(
            read: {
                var found: CFTypeRef?
                let status = SecItemCopyMatching(place.merging([kSecReturnData: true]) { $1 } as CFDictionary, &found)
                return (status, found as? Data)
            },
            add: { SecItemAdd(place.merging([kSecValueData: $0, kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly]) { $1 } as CFDictionary, nil) }
        )
    }
}
