import SwiftUI

/// A sheet of handmade paper: a few fibres that were not pressed flat, and light that falls from the upper left. It never moves.
struct InkBackdrop: View {
    @Environment(\.colors) private var colors
    @Environment(\.colorScheme) private var scheme
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        Rectangle().fill(.ground)
            .overlay {
                // with more contrast there is only paper
                if contrast == .standard {
                    ZStack {
                        LinearGradient(colors: [colors.card.opacity(scheme == .dark ? 0.55 : 0.8), colors.card.opacity(0), colors.ink.opacity(scheme == .dark ? 0 : 0.022)], startPoint: .topLeading, endPoint: .bottomTrailing)
                        if let grain = Self.grain { Image(decorative: grain, scale: 3).resizable(resizingMode: .tile).opacity(scheme == .dark ? 0.55 : 1) }
                        InkSheet(ink: colors.signalText, light: colors.card, strength: scheme == .dark ? 0.75 : 1)
                    }
                }
            }
    }

    private static let grain: CGImage? = {
        let side = 384
        let tooth = 0.6 * InkPlane.grain(side: side) + 0.4 * InkPlane.hills(side: side, count: 128, seed: 41)
        return InkPrint(pigment: InkPlane(side: side, all: 0), wash: tooth.through(InkCurve(over: 0...1) { height in 0.05 * height }))
            .picture(in: InkTones(dense: [0.35, 0.42, 0.52], pale: [0.35, 0.42, 0.52]))
    }()
}

/// The fibres, dark ones and bright ones.
private struct InkSheet: View {
    let ink: Color
    let light: Color
    let strength: Double

    var body: some View {
        Canvas { context, size in
            var dice = InkDice(seed: 42)
            for fibre in 0..<230 {
                let start = CGPoint(x: CGFloat(dice.roll()) * size.width, y: CGFloat(dice.roll()) * size.height)
                let length = 14 + 62 * pow(CGFloat(dice.roll()), 2), angle = CGFloat(dice.roll()) * 2 * .pi, bow = (CGFloat(dice.roll()) - 0.5) * 1.7
                var path = Path()
                path.move(to: start)
                path.addCurve(
                    to: CGPoint(x: start.x + cos(angle) * length, y: start.y + sin(angle) * length),
                    control1: CGPoint(x: start.x + cos(angle + bow) * length * 0.4, y: start.y + sin(angle + bow) * length * 0.4),
                    control2: CGPoint(x: start.x + cos(angle - bow * 0.6) * length * 0.7, y: start.y + sin(angle - bow * 0.6) * length * 0.7)
                )
                let isDark = fibre.isMultiple(of: 3)
                let shade = (isDark ? ink : light).opacity((isDark ? 0.05 + 0.07 * Double(dice.roll()) : 0.35 + 0.4 * Double(dice.roll())) * strength)
                context.stroke(path, with: .color(shade), style: StrokeStyle(lineWidth: 0.5 + 0.5 * CGFloat(dice.roll()), lineCap: .round))
            }
        }
    }
}
