import SwiftUI

struct VermilionStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            let sun = min(168, area.size.height * 0.62)
            VStack(spacing: 0) {
                Circle()
                    .fill(colors.signal)
                    .frame(width: sun, height: sun)
                    .overlay { KitPhaseSign(flight: flight, scale: 0.28, ink: .onSignal) }
                Rectangle().fill(colors.ink.opacity(0.35)).frame(width: 1, height: max(area.size.height - sun, 24))
            }
            .frame(width: area.size.width, height: area.size.height)
        }
        .contentShape(.rect)
    }
}
