import SwiftUI

/// The instrument skydivers read on the way down. Listening moves the needle with the voice, every step brings it
/// closer to the ground, and zero means it is done.
struct Altimeter: View {
    let phase: Phase
    let steps: Int
    let level: () -> Float

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30, paused: phase != .listening)) { _ in
            Face()
                .overlay { Needle(altitude: altitude).fill(Color(.signal)) }
                .overlay { Hub(symbol: phase.symbol, isBusy: phase == .working || phase == .asking) }
                .animation(phase == .listening ? .linear(duration: 0.09) : .spring(duration: 0.7, bounce: 0.25), value: altitude)
        }
        .aspectRatio(1, contentMode: .fit)
    }

    /// 1 is the top of the jump, 0 the ground.
    private var altitude: Double {
        switch phase {
        case .idle, .landed: 0
        case .listening: 0.08 + Double(level()) * 0.8
        // the way down is never known, so every step takes a third of what is left
        case .working, .asking: 0.92 * pow(0.68, Double(steps))
        case .failed: 0.5
        }
    }
}

private struct Face: View {
    var body: some View {
        Canvas { context, size in
            let center = CGPoint(x: size.width / 2, y: size.height / 2)
            let radius = min(size.width, size.height) / 2
            context.fill(Circle().path(in: CGRect(origin: .zero, size: size)), with: .color(Color(.dial)))
            for tick in 0..<60 {
                let isMajor = tick.isMultiple(of: 5)
                let direction = CGPoint(x: sin(Double(tick) * .pi / 30), y: -cos(Double(tick) * .pi / 30))
                let inner = radius * (isMajor ? 0.83 : 0.88), outer = radius * 0.93
                var line = Path()
                line.move(to: CGPoint(x: center.x + direction.x * inner, y: center.y + direction.y * inner))
                line.addLine(to: CGPoint(x: center.x + direction.x * outer, y: center.y + direction.y * outer))
                context.stroke(line, with: .color(.white.opacity(isMajor ? 0.95 : 0.35)), style: StrokeStyle(lineWidth: radius * (isMajor ? 0.022 : 0.012), lineCap: .round))
            }
            for number in stride(from: 0, to: 12, by: 3) {
                let angle = Double(number) * .pi / 6
                let text = Text(verbatim: "\(number)").font(.system(size: radius * 0.16, weight: .semibold).width(.expanded)).foregroundStyle(.white)
                context.draw(text, at: CGPoint(x: center.x + sin(angle) * radius * 0.68, y: center.y - cos(angle) * radius * 0.68))
            }
        }
        .accessibilityHidden(true)
    }
}

/// Points at an altitude, clockwise from zero at the top.
private struct Needle: Shape {
    var altitude: Double

    var animatableData: Double {
        get { altitude }
        set { altitude = newValue }
    }

    func path(in rect: CGRect) -> Path {
        let radius = min(rect.width, rect.height) / 2
        let angle = altitude * 2 * .pi
        let tip = radius * 0.54, half = radius * 0.03
        var path = Path()
        path.move(to: CGPoint(x: 0, y: -tip))
        path.addLine(to: CGPoint(x: half * 1.6, y: -radius * 0.15))
        path.addLine(to: CGPoint(x: -half * 1.6, y: -radius * 0.15))
        path.closeSubpath()
        return path.applying(CGAffineTransform(rotationAngle: angle)).offsetBy(dx: rect.midX, dy: rect.midY)
    }
}

private struct Hub: View {
    let symbol: String
    let isBusy: Bool

    var body: some View {
        GeometryReader { geometry in
            let size = min(geometry.size.width, geometry.size.height) * 0.24
            Circle()
                .fill(Color(.signal))
                .overlay {
                    Image(systemName: symbol)
                        .font(.system(size: size * 0.4, weight: .bold))
                        .foregroundStyle(.black)
                        .contentTransition(.symbolEffect(.replace))
                        .symbolEffect(.pulse, isActive: isBusy)
                }
                .frame(width: size, height: size)
                .position(x: geometry.size.width / 2, y: geometry.size.height / 2)
        }
    }
}

#Preview("Dinliyor") { Altimeter(phase: .listening, steps: 0, level: { 0.5 }).padding(40) }
#Preview("İniyor") { Altimeter(phase: .working, steps: 2, level: { 0 }).padding(40) }
