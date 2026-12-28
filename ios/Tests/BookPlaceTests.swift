@testable import Freefall
import Foundation
import Security
import Testing

/// The Keychain is played here: an app that nobody has signed may not use that of the simulator (-34018).
@Suite("The place of the agent's book")
struct BookPlaceTests {
    private final class Played {
        var status = errSecItemNotFound, content: Data?, added = errSecSuccess, writes = 0

        var entry: BookPlace.Entry {
            BookPlace.Entry(read: { (self.status, self.content) }, add: { key in
                self.writes += 1
                if self.added == errSecSuccess { (self.status, self.content) = (errSecSuccess, key) }
                return self.added
            })
        }
    }

    private func with(_ body: (URL) throws -> Void) rethrows {
        let own = URL.temporaryDirectory.appending(path: "test-\(UUID().uuidString)")
        // the folder is of this test alone
        defer { try? FileManager.default.removeItem(at: own) }
        try body(own.appending(path: "Agent"))
    }

    @Test("the key is made once and is the same ever after")
    func once() throws {
        try with { folder in
            let played = Played()
            let first = try BookPlace.open(folder: folder, entry: played.entry), again = try BookPlace.open(folder: folder, entry: played.entry)
            #expect(first == again && played.writes == 1)
            #expect(first.key.count == 32 && first.key != Data(count: 32))
            let other = try BookPlace.open(folder: folder, entry: Played().entry)
            #expect(other.key != first.key)
        }
    }

    @Test("a Keychain that refuses, or holds something else, gets no new key", arguments: [
        (errSecInteractionNotAllowed, Data?.none, BookPlace.Trouble.keyRefused(errSecInteractionNotAllowed)),
        (errSecSuccess, Data([1, 2, 3]), .keyUnreadable),
        (errSecSuccess, nil, .keyUnreadable),
    ])
    func refused(status: OSStatus, content: Data?, trouble: BookPlace.Trouble) {
        with { folder in
            let played = Played()
            (played.status, played.content) = (status, content)
            #expect(throws: trouble) { try BookPlace.open(folder: folder, entry: played.entry) }
            #expect(played.writes == 0 && played.content == content)
        }
    }

    @Test("a key that could not be kept is not used")
    func notKept() {
        with { folder in
            let played = Played()
            played.added = errSecInteractionNotAllowed
            #expect(throws: BookPlace.Trouble.keyRefused(errSecInteractionNotAllowed)) { try BookPlace.open(folder: folder, entry: played.entry) }
        }
    }

    @Test("the folder is there and in no backup, and a file in its place is said")
    func folder() throws {
        try with { folder in
            _ = try BookPlace.open(folder: folder, entry: Played().entry)
            let values = try folder.resourceValues(forKeys: [.isExcludedFromBackupKey])
            #expect(values.isExcludedFromBackup == true)
        }
        try with { folder in
            try FileManager.default.createDirectory(at: folder.deletingLastPathComponent(), withIntermediateDirectories: true)
            try Data("x".utf8).write(to: folder)
            let played = Played()
            #expect(throws: BookPlace.Trouble.self) { try BookPlace.open(folder: folder, entry: played.entry) }
            #expect(played.writes == 0)
        }
    }
}
