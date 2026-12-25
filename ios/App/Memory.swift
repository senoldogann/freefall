import Observation
import Reflex

/// What the Mac remembers about the owner, as it told it last. The phone writes none of it down.
@MainActor
@Observable
final class Memory {
    /// Everything of one kind.
    struct Chapter: Identifiable, Equatable {
        let kind: Remembered.Kind
        var rows: [Remembered]

        var id: Remembered.Kind { kind }
    }

    /// Only those that have something in them.
    private(set) var chapters: [Chapter] = []

    /// Takes what the owner wants to the Mac.
    @ObservationIgnored var onCorrection: (Correction) -> Void = { _ in }

    func show(_ rows: [Remembered]) {
        chapters = Remembered.Kind.allCases.compactMap { kind in
            let mine = rows.filter { $0.kind == kind }
            return mine.isEmpty ? nil : Chapter(kind: kind, rows: mine)
        }
    }

    // What he does shows at once. The Mac has the last word a moment later: it sends everything anew.

    func forget(_ row: Remembered) {
        onCorrection(.forget(id: row.id))
        show(rows.filter { $0.id != row.id })
    }

    func change(_ row: Remembered, to text: String) {
        onCorrection(.change(id: row.id, text: text))
        replace(Remembered(id: row.id, kind: row.kind, text: text, reason: row.reason, isLocked: row.isLocked))
    }

    func lock(_ row: Remembered, _ isLocked: Bool) {
        onCorrection(.lock(id: row.id, isLocked: isLocked))
        // its sentence may have been written anew a moment ago
        let text = rows.first { $0.id == row.id }?.text ?? row.text
        replace(Remembered(id: row.id, kind: row.kind, text: text, reason: row.reason, isLocked: isLocked))
    }

    func forgetEverything() {
        onCorrection(.forgetEverything)
        show([])
    }

    private var rows: [Remembered] { chapters.flatMap(\.rows) }

    private func replace(_ new: Remembered) { show(rows.map { $0.id == new.id ? new : $0 }) }
}
