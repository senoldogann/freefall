import SwiftUI

/// A page of a magazine whose only picture is a sign of punctuation: a quotation mark until somebody speaks, three dots while something
/// is being done, a question mark, a full stop. The voice is the line of a pen. Each of them has a round part, and that is where
/// the sign stands which tells that it is a button.
struct EditorialStage: View {
    let flight: Flight
    @Environment(\.lettering) private var lettering
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            let high = min(area.size.height, area.size.width * 0.86)
            ZStack {
                switch flight.phase {
                case .idle:
                    quote.frame(width: high * 0.98, height: high * 0.74)
                    dot(high * 0.40, sign: true).offset(x: high * 0.29, y: high * 0.17)
                case .listening:
                    pen.frame(width: area.size.width + 48, height: high * 0.80)
                    dot(high * 0.40, sign: true)
                case .working:
                    HStack(spacing: high * 0.13) {
                        dot(high * 0.27, sign: false)
                        dot(high * 0.27, sign: true)
                        dot(high * 0.27, sign: false)
                    }
                case .landed: dot(high * 0.46, sign: true).offset(y: high * 0.16)
                case .asking, .failed:
                    Text(verbatim: flight.phase == .asking ? "?" : "!")
                        .font(lettering.font(Cut(.paper, .largeTitle, .heavy), points: high * 0.98))
                        .foregroundStyle(flight.phase == .failed ? .alert : .ink)
                        .fixedSize()
                        .offset(y: -high * 0.03)
                }
            }
            .frame(width: area.size.width, height: area.size.height)
        }
        .contentShape(.rect)
        .scaleEffect(flight.isPressed ? 0.97 : 1)
        .accessibilityHidden(true)
    }

    /// Two raindrops that hang from their tails, as large type has them.
    private var quote: some View {
        HStack(spacing: 0) { ForEach(0..<2, id: \.self) { _ in QuoteShape().fill(.ink) } }
    }

    private var pen: some View {
        Rectangle().fill(ShaderLibrary.bundle(.module).penLine(.boundingRect, .float(flight.time), .float(max(flight.level, 0.05)), .color(colors.ink)))
    }

    private func dot(_ size: CGFloat, sign: Bool) -> some View {
        Circle().fill(.ink).frame(width: size, height: size).overlay { if sign { KitPhaseSign(flight: flight, scale: 0.50, ink: .ground) } }
    }
}

/// One half of an opening quotation mark: a ball, and a tail that rises from its left side and bends to the right.
private struct QuoteShape: Shape {
    func path(in rect: CGRect) -> Path {
        let at = { (x: CGFloat, y: CGFloat) in CGPoint(x: rect.minX + x * rect.width, y: rect.minY + y * rect.height) }
        return Path { path in
            path.move(to: at(0.80, 0.02))
            path.addCurve(to: at(0.09, 0.70), control1: at(0.38, 0.10), control2: at(0.09, 0.36))
            path.addCurve(to: at(0.50, 1.0), control1: at(0.09, 0.88), control2: at(0.26, 1.0))
            path.addCurve(to: at(0.91, 0.725), control1: at(0.73, 1.0), control2: at(0.91, 0.88))
            path.addCurve(to: at(0.52, 0.455), control1: at(0.91, 0.57), control2: at(0.75, 0.455))
            path.addCurve(to: at(0.36, 0.475), control1: at(0.46, 0.455), control2: at(0.40, 0.46))
            path.addCurve(to: at(0.86, 0.11), control1: at(0.40, 0.29), control2: at(0.58, 0.16))
            path.closeSubpath()
        }
    }
}
