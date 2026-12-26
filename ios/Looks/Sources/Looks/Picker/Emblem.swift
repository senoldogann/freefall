import SwiftUI

/// The thing that a 2027 look is about, in a square and without a sign on it. Its icon and its badge are cut out of this picture.
public struct Emblem: View {
    private let look: Look
    private let phase: Phase
    private let level: Double

    /// `phase` and `level` are how it is shown: some things are only themselves while somebody speaks.
    public init(look: Look, phase: Phase, level: Double) {
        self.look = look
        self.phase = phase
        self.level = level
    }

    public var body: some View {
        let flight = Flight(phase: phase, altitude: 0, heard: "", status: "", inquiry: nil)
        let parts = HomeParts(state: HomeState(flight: flight, notices: [], needsPermission: false, hasPast: true), level: { [level] in level }, actions: .none, writing: WritingFocus(), answer: nil, isUnfolded: false, unfold: { _ in })
        look.drawing.anyHome(parts)
            .background { look.drawing.anyBackdrop(flight) }
            .environment(\.isEmblem, true)
            .wearing(Taste(look: look.id, family: nil, size: .system))
    }
}
