import SwiftUI

struct CapsuleStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        Fitted { side in
            ZStack {
                Capsule()
                    .strokeBorder(colors.line, lineWidth: 10)
                    .background { Capsule().fill(colors.card.opacity(0.55)) }
                    .frame(width: side * 0.42, height: side * 0.86)
                KitRings(flight: flight, count: 3)
                    .frame(width: side * 0.36, height: side * 0.36)
                    .shadow(color: colors.signal.opacity(0.45), radius: 10)
                KitPhaseSign(flight: flight, scale: 0.14)
            }
        }
        .contentShape(.rect)
    }
}
