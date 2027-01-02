import CryptoKit
import Foundation

/// Where chats lie: sealed, on this phone only and in no backup. What an agent has read for its owner is in them, such as a message or an account, so nobody who gets
/// hold of the files can read them without the key from the Keychain of this phone. What is erased is gone from the disk.
struct ChatShelf: Sendable {
    private let folder: URL
    private let key: SymmetricKey

    /// `secret` is the key of the agent's book (`BookPlace`). Of one key for two kinds of sealing nobody has proved that it is safe, so this one is made of it.
    init(in folder: URL, secret: Data) throws {
        self.folder = folder
        key = HKDF<SHA256>.deriveKey(inputKeyMaterial: SymmetricKey(data: secret), info: Data("freefall chats".utf8), outputByteCount: 32)
        // requests come while the phone is locked, too, but not before it was unlocked once
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.protectionKey: FileProtectionType.completeUntilFirstUserAuthentication])
        var (place, values) = (folder, URLResourceValues())
        values.isExcludedFromBackup = true
        try place.setResourceValues(values)
    }

    /// Nil if nothing was written yet. What cannot be read throws, so that nobody takes it for nothing and writes over it.
    func read<Content: Decodable>(_ name: String, as _: Content.Type) throws -> Content? {
        try bytes(of: name).map { try JSONDecoder().decode(Content.self, from: $0) }
    }

    /// Nil if it is not there. It may be sealed with another key, and then this throws.
    func bytes(of name: String) throws -> Data? {
        do {
            let sealed = try Data(contentsOf: folder.appending(path: name))
            return try AES.GCM.open(AES.GCM.SealedBox(combined: sealed), using: key, authenticating: Data(name.utf8))
        } catch CocoaError.fileReadNoSuchFile {
            return nil
        }
    }

    func write(_ content: some Encodable, as name: String) throws { try write(bytes: JSONEncoder().encode(content), as: name) }

    /// The name is sealed with it, so that one file cannot take the place of another.
    func write(bytes: Data, as name: String) throws {
        guard let sealed = try AES.GCM.seal(bytes, using: key, authenticating: Data(name.utf8)).combined else { throw CocoaError(.fileWriteUnknown) }
        try sealed.write(to: folder.appending(path: name), options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
    }

    /// Keeps what cannot be read, where nothing is written over it.
    func setAside(_ name: String) throws { try FileManager.default.moveItem(at: folder.appending(path: name), to: folder.appending(path: name + ".unread")) }

    /// Nothing there is already gone.
    func erase(_ name: String) throws {
        do { try FileManager.default.removeItem(at: folder.appending(path: name)) } catch CocoaError.fileNoSuchFile {}
    }

    var names: [String] { (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? [] }
}
