import SwiftUI

struct AuroraStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    var body: some View {
        ZStack {
            KitBands(flight: flight, tint: colors.signal)
            Circle().fill(colors.ground).strokeBorder(colors.signal.opacity(0.7), lineWidth: 2).padding(70)
            KitPhaseSign(flight: flight, scale: 0.16)
        }
        .contentShape(.circle)
    }
}
