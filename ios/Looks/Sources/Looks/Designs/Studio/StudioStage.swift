import SwiftUI

struct StudioStage: View {
    let flight: Flight
    @Environment(\.look) private var look
    var body: some View {
        VStack(spacing: 16) {
            KitLouvers().frame(height: 90)
                .padding(12)
                .surface(.card, in: look.corners[\.card])
            KitVU(flight: flight)
            KitPhaseSign(flight: flight, scale: 0.2).frame(height: 44)
        }
        .contentShape(.rect)
    }
}
