import SwiftUI
import Synchronization

/// Paper and brush, made once. That takes a fifth of a second, too long to keep the first picture after the start waiting.
enum InkStudio {
    static let paper = InkPaper()
    static let ring = InkRing()
    private static let isOpen = Atomic(false)

    static var isReady: Bool { isOpen.load(ordering: .acquiring) }

    static func open() async {
        guard !isReady else { return }
        async let paper = Task.detached(priority: .userInitiated) { _ = Self.paper }.value
        async let ring = Task.detached(priority: .userInitiated) { _ = Self.ring }.value
        _ = await (paper, ring)
        isOpen.store(true, ordering: .releasing)
    }
}

/// What stands on the page until paper and brush are there.
struct InkSketch: View {
    let phase: Phase

    var body: some View {
        Fitted { side in
            switch phase {
            case .idle, .listening, .failed: InkBlob(reach: 0, fingers: 0).fill(.ink).padding(side * CGFloat(1 - InkPaper.radius) / 2)
            case .working: InkBlob(reach: 0, fingers: 0).fill(.ink).padding(side * 0.33)
            case .asking: EmptyView()
            case .landed: InkEnso(round: 1.1, hairs: 24, breadth: 0.09).fill(.ink).padding(side * 0.03)
            }
        }
    }
}

/// The drop at one moment.
struct InkSoakPicture: View {
    let soak: InkSoak

    var body: some View { InkPrint(layers: soak.print(on: InkStudio.paper)) }
}

/// The ring at one moment.
struct InkRoundPicture: View {
    let round: InkRound

    var body: some View { InkPrint(layers: round.print(with: InkStudio.ring)) }
}
