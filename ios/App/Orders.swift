import Foundation

/// What the Mac had the phone do by itself, by number. An answer can get lost on the way, and iOS may end the app before the
/// Mac asks again. Whoever asks for the same number again gets the same answer, and nothing is done twice.
@MainActor
final class Orders {
    private struct Entry: Codable {
        let id: String
        /// Nil if it was begun and nobody knows what came of it.
        let outcome: ToMac.Outcome?
    }

    private static let file = URL.applicationSupportDirectory.appending(path: "orders.json")
    private static let most = 100

    private var running: [String: Task<ToMac.Outcome?, Never>] = [:]
    private var entries: [Entry]
    /// Told what went wrong with keeping them.
    private let onProblem: (String) -> Void

    init(onProblem: @escaping (String) -> Void) {
        self.onProblem = onProblem
        entries = (try? JSONDecoder().decode([Entry].self, from: Data(contentsOf: Self.file))) ?? []
    }

    /// Does the work when a number comes for the first time. Nil: the app was ended in the middle of it.
    func outcome(of id: String, doing work: @escaping @MainActor () async -> ToMac.Outcome) -> Task<ToMac.Outcome?, Never> {
        if let task = running[id] { return task }
        if let entry = entries.first(where: { $0.id == id }) { return Task { entry.outcome } }
        keep(Entry(id: id, outcome: nil))
        let task = Task { () -> ToMac.Outcome? in
            let outcome = await work()
            keep(Entry(id: id, outcome: outcome))
            return outcome
        }
        running[id] = task
        return task
    }

    /// On the disk before anything is done: this takes a millisecond, and nobody else can say later what was begun.
    private func keep(_ entry: Entry) {
        entries = Array(([entry] + entries.filter { $0.id != entry.id }).prefix(Self.most))
        do {
            try FileManager.default.createDirectory(at: .applicationSupportDirectory, withIntermediateDirectories: true)
            try JSONEncoder().encode(entries).write(to: Self.file, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
        } catch {
            onProblem("an order was not kept: \(error)")
        }
    }
}
