import SwiftUI

struct GlowStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    var body: some View {
        ZStack {
            KitBands(flight: flight, tint: colors.signal)
            KitPhaseSign(flight: flight, scale: 0.18, isCleared: true)
        }
        .contentShape(.rect)
    }
}
