import Foundation

/// What Go, Rust or Swift write before they end this process. Nobody reads the error output of a tunnel, so it goes into a file, and the next
/// tunnel puts its end into the diary: the reason, never what was read or said, which none of them writes there.
enum LastWords {
    private static let file = URL.temporaryDirectory.appending(path: "last-words")
    private static let mostLines = 3, mostLetters = 160

    static func listen() {
        try? FileManager.default.createDirectory(at: .applicationSupportDirectory, withIntermediateDirectories: true)
        let words = (try? String(contentsOf: file, encoding: .utf8)) ?? ""
        for line in words.split(separator: "\n").suffix(mostLines) { Diary.note("the last one said: \(line.prefix(mostLetters))") }
        let path = file.path(percentEncoded: false)
        let file = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0o600)
        guard file >= 0 else { return }
        dup2(file, STDERR_FILENO)
        close(file)
    }
}
