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
        GeometryReader { area in
            Running(flight: flight, level: { [level] in level }, rate: nil) { flight in
                look.drawing.anyAura(flight, around: CGRect(origin: .zero, size: area.size))
            }
            StagePicture(flight: flight, level: level).frame(width: area.size.width, height: area.size.height)
        }
        .background { look.drawing.anyBackdrop(flight) }
        .environment(\.isEmblem, true)
        .wearing(Taste(look: look.id, family: nil, size: .system))
    }
}
