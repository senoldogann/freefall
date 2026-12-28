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

    private let file: KeptFile<[Entry]>
    private static let most = 100

    private var running: [String: Task<ToMac.Outcome?, Never>] = [:]
    /// Nil as long as the file cannot be read. Nothing is written over it then.
    private var entries: [Entry]?
    /// Told what went wrong with keeping them.
    private let onProblem: (String) -> Void

    init(file: URL, onProblem: @escaping (String) -> Void) {
        self.file = KeptFile(at: file)
        self.onProblem = onProblem
    }

    private func load() -> [Entry]? {
        if let entries { return entries }
        switch file.read() {
        case let .content(kept): entries = kept
        case .nothing:
            // to refuse everything because of a list that nobody can read would be for ever; something done twice can be taken back
            if file.isThere { onProblem("the list of what was done could not be understood, and a new one begins") }
            entries = []
        case .notNow: break
        }
        return entries
    }

    /// Does the work when a number comes for the first time, and only once that number is on the disk. Nil: the app was ended in the middle of it.
    func outcome(of id: String, doing work: @escaping @MainActor () async -> ToMac.Outcome) -> Task<ToMac.Outcome?, Never> {
        if let task = running[id] { return task }
        guard let entries = load() else {
            return refused("what was done before cannot be read now", priorUnknown: true)
        }
        if let entry = entries.first(where: { $0.id == id }) { return Task { entry.outcome } }
        guard keep(Entry(id: id, outcome: nil), with: entries) else {
            return refused("it could not be written down", priorUnknown: nil)
        }
        let task = Task { () -> ToMac.Outcome? in
            let outcome = await work()
            // it is done, whether that can be written down or not
            if let entries = load() { _ = keep(Entry(id: id, outcome: outcome), with: entries) }
            return outcome
        }
        running[id] = task
        return task
    }

    private func refused(_ why: String, priorUnknown: Bool?) -> Task<ToMac.Outcome?, Never> {
        onProblem("an order was refused: \(why)")
        return Task { ToMac.Outcome(isDone: false, text: why, priorUnknown: priorUnknown) }
    }

    /// Whether it is on the disk. This takes a millisecond, and nobody else can say later what was begun.
    private func keep(_ entry: Entry, with current: [Entry]) -> Bool {
        let updated = Array(([entry] + current.filter { $0.id != entry.id }).prefix(Self.most))
        do {
            try file.put(updated)
            entries = updated
            return true
        } catch {
            // the file may have been replaced all the same, so the next one reads it again
            entries = nil
            onProblem("an order was not kept: \(error)")
            return false
        }
    }
}
