import SwiftUI

/// The instrument skydivers read on the way down, drawn at any size: large on the phone's screen, tiny in the Dynamic
/// Island. 1 is the top of the jump, 0 the ground.
struct AltimeterFace: View {
    /// Small dials keep only what can still be told apart.
    enum Detail { case needle, low, full }

    let altitude: Double
    let detail: Detail

    var body: some View {
        ZStack {
            if detail != .needle { Ticks(isDetailed: detail == .full) }
            Needle(altitude: altitude, weight: weight).fill(.signal)
        }
        .aspectRatio(1, contentMode: .fit)
        .accessibilityHidden(true)
    }

    private var weight: Double {
        switch detail {
        case .full: 1
        case .low: 1.9
        case .needle: 2.6
        }
    }
}

private struct Ticks: View {
    let isDetailed: Bool
    @Environment(\.colors) private var colors
    @Environment(\.lettering) private var lettering

    private static let digits = Cut(.sanFrancisco, .headline, .semibold).width(.expanded)

    var body: some View {
        Canvas { context, size in
            let center = CGPoint(x: size.width / 2, y: size.height / 2)
            let radius = min(size.width, size.height) / 2
            func point(_ angle: Double, _ distance: Double) -> CGPoint {
                CGPoint(x: center.x + sin(angle) * radius * distance, y: center.y - cos(angle) * radius * distance)
            }
            let count = isDetailed ? 60 : 8
            for tick in 0..<count {
                let isMajor = !isDetailed || tick.isMultiple(of: 5)
                let angle = Double(tick) * 2 * .pi / Double(count)
                var line = Path()
                line.move(to: point(angle, isDetailed ? (isMajor ? 0.80 : 0.85) : 0.72))
                line.addLine(to: point(angle, 0.90))
                let width = radius * (isDetailed ? (isMajor ? 0.022 : 0.011) : 0.11)
                context.stroke(line, with: .color(colors.ink.opacity(isMajor ? 0.95 : 0.4)), style: StrokeStyle(lineWidth: width, lineCap: .round))
            }
            guard isDetailed else { return }
            for number in stride(from: 0, to: 12, by: 3) {
                let text = Text(verbatim: "\(number)").font(lettering.font(Self.digits, points: radius * 0.16)).foregroundStyle(colors.ink)
                context.draw(text, at: point(Double(number) * .pi / 6, 0.64))
            }
        }
    }
}

/// Points at an altitude, clockwise from zero at the top.
private struct Needle: Shape {
    var altitude: Double
    /// Small needles have to be thicker to be seen.
    let weight: Double

    var animatableData: Double {
        get { altitude }
        set { altitude = newValue }
    }

    func path(in rect: CGRect) -> Path {
        let radius = min(rect.width, rect.height) / 2
        var path = Path()
        let half = radius * 0.055 * weight, hub = radius * 0.12 * (1 + (weight - 1) * 0.6)
        path.move(to: CGPoint(x: 0, y: -radius * 0.54))
        path.addLine(to: CGPoint(x: half, y: 0))
        path.addLine(to: CGPoint(x: -half, y: 0))
        path.closeSubpath()
        path.addEllipse(in: CGRect(x: -hub, y: -hub, width: hub * 2, height: hub * 2))
        return path.applying(CGAffineTransform(rotationAngle: altitude * 2 * .pi)).offsetBy(dx: rect.midX, dy: rect.midY)
    }
}
