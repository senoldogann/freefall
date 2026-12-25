import SwiftUI

struct CeramicStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    var body: some View {
        Fitted { side in
            ZStack {
                Circle().fill(colors.card).overlay { Circle().strokeBorder(colors.line, lineWidth: 10) }
                ForEach(0..<36, id: \.self) { tick in
                    Capsule().fill(colors.soft.opacity(0.45)).frame(width: 2, height: side * 0.06)
                        .offset(y: -side * 0.42)
                        .rotationEffect(.degrees(Double(tick) / 36 * 360))
                }
                Circle().fill(colors.signal).frame(width: side * 0.46, height: side * 0.46)
                    .overlay { KitPhaseSign(flight: flight, scale: 0.42).foregroundStyle(.onSignal) }
                    .shadow(color: colors.signal.opacity(0.35), radius: 12, y: 6)
            }
        }
        .contentShape(.circle)
        .scaleEffect(flight.isPressed ? 0.97 : 1)
    }
}
