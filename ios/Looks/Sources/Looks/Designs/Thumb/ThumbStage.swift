import SwiftUI

struct ThumbStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    var body: some View {
        ZStack {
            KitBands(flight: flight, tint: colors.signal)
            KitPhaseSign(flight: flight, scale: 0.2, isCleared: true)
        }
        .contentShape(.rect)
    }
}
