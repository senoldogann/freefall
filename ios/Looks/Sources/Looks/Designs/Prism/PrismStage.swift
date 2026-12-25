import SwiftUI

struct PrismStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    var body: some View {
        ZStack {
            KitRings(flight: flight, count: 3)
            Triangle()
                .fill(LinearGradient(colors: [colors.signal.opacity(0.15), colors.card, colors.signal.opacity(0.35)], startPoint: .top, endPoint: .bottom))
                .overlay { Triangle().stroke(colors.line, lineWidth: 1) }
                .padding(48)
            KitPhaseSign(flight: flight, scale: 0.16).offset(y: 12)
        }
        .contentShape(.rect)
    }
}

private struct Triangle: Shape {
    func path(in rect: CGRect) -> Path {
        Path { path in
            path.move(to: CGPoint(x: rect.midX, y: rect.minY))
            path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY))
            path.addLine(to: CGPoint(x: rect.minX, y: rect.maxY))
            path.closeSubpath()
        }
    }
}
