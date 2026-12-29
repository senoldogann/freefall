import Observation
import Reflex

/// What the Mac remembers about the owner, as it told it last.
@MainActor
@Observable
final class Memory {
    private(set) var rows: [Remembered] = []

    /// Takes what the owner wants to the Mac.
    @ObservationIgnored var onCorrection: (Correction) -> Void = { _ in }

    func show(_ rows: [Remembered]) { self.rows = rows }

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
        replace(Remembered(id: row.id, kind: row.kind, text: row.text, reason: row.reason, isLocked: isLocked))
    }

    func forgetEverything() {
        onCorrection(.forgetEverything)
        show([])
    }

    private func replace(_ new: Remembered) { show(rows.map { $0.id == new.id ? new : $0 }) }
}
