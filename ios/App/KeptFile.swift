import Foundation

/// Something in a file of its own that only this phone can read, and that iOS is asked to leave out of backups: what is deleted here should not live
/// on there. On a phone that nobody has unlocked since it started it is there and cannot be read yet.
struct KeptFile<Content: Codable & Sendable>: Sendable {
    enum Reading {
        case content(Content)
        /// Nothing was written yet, or it was written by a version that meant something else by it.
        case nothing
        case notNow
    }

    private let file: URL

    init(_ name: String) { file = .applicationSupportDirectory.appending(path: name) }

    init(at file: URL) { self.file = file }

    var isThere: Bool { FileManager.default.fileExists(atPath: file.path) }

    func read() -> Reading {
        do {
            let bytes = try Data(contentsOf: file)
            return (try? JSONDecoder().decode(Content.self, from: bytes)).map(Reading.content) ?? .nothing
        } catch CocoaError.fileReadNoSuchFile {
            return .nothing
        } catch {
            return .notNow
        }
    }

    @concurrent
    func write(_ content: Content) async throws { try put(content) }

    /// Gone from the disk, not only emptied. Nothing there is already gone.
    func erase() throws {
        do { try FileManager.default.removeItem(at: file) } catch CocoaError.fileNoSuchFile {}
    }

    /// The same for whoever may not go on before it is on the disk.
    func put(_ content: Content) throws {
        // iOS does not make this folder by itself
        try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try JSONEncoder().encode(content).write(to: file, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
        // every writing makes a new file
        var (file, values) = (file, URLResourceValues())
        values.isExcludedFromBackup = true
        try file.setResourceValues(values)
    }
}
