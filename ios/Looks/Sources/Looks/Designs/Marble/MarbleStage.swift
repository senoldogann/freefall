import SwiftUI

struct MarbleStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        Fitted { side in
            ZStack {
                Circle()
                    .fill(colors.card)
                    .overlay { Circle().strokeBorder(colors.line, lineWidth: side * 0.08) }
                    .frame(width: side * 0.72, height: side * 0.72)
                    .shadow(color: colors.ink.opacity(0.12), radius: 10, y: 6)
                KitWave(flight: flight, waves: 1.1)
                    .frame(width: side * 0.86, height: 22)
                    .offset(y: side * 0.42)
                KitPhaseSign(flight: flight, scale: 0.14)
            }
        }
        .contentShape(.circle)
    }
}
