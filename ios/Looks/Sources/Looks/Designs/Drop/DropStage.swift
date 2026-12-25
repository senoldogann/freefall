import SwiftUI

/// The drop. Its height is the way still to go, and on the ground lies the ring it falls into.
struct DropStage: View {
    let flight: Flight
    @Environment(\.look) private var look
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        GeometryReader { area in
            let form = DropForm(flight, height: area.size.height), colours = DropColours(scheme: scheme)
            ZStack(alignment: .top) {
                DropRings(phase: flight.phase, nearness: 1 - flight.altitude, colours: colours)
                DropShadow(form: form, height: area.size.height, colours: colours)
                water(form, colours)
                DropSplash(phase: flight.phase, colours: colours)
                DropGleam(form: form)
                DropSign(phase: flight.phase, form: form)
            }
            .animation(flight.phase == .listening ? Motion.voice : look.motion.settle, value: form)
        }
        .scaleEffect(flight.isPressed ? 0.985 : 1, anchor: .top)
        .contentShape(.rect)
    }

    private var tremble: Double {
        switch flight.phase {
        case .listening: 0.012 + flight.level * 0.075
        case .working: 0.05
        case .asking: 0.02
        case .idle, .landed, .failed: 0
        }
    }

    /// Light comes in at the upper left, is bent, and gathers at the lower right: that is what makes water look like water.
    private func water(_ form: DropForm, _ colours: DropColours) -> some View {
        let water = DropWater(form: form, tremble: tremble, time: flight.time.truncatingRemainder(dividingBy: 400))
        return water
            .fill(
                LinearGradient(stops: colours.water, startPoint: .top, endPoint: .bottom)
                    .shadow(.inner(color: colours.edge, radius: 13, x: -5, y: -8))
                    .shadow(.inner(color: colours.rim, radius: 4, x: 2.5, y: 4))
            )
            .overlay(alignment: .top) {
                DropCurrent(form: form, isWarm: flight.phase == .asking || flight.phase == .failed, sway: flight.isStill ? 0 : sin(flight.time * 1.1), colours: colours)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                    .mask { water }
            }
            .overlay { water.stroke(colours.outline, lineWidth: 1) }
    }
}

/// The colours that move slowly inside the drop. When it is the owner's turn, or something went wrong, they are warm.
private struct DropCurrent: View {
    let form: DropForm
    let isWarm: Bool
    let sway: Double
    let colours: DropColours

    var body: some View {
        let axes = form.axes
        ZStack {
            Ellipse()
                .fill(EllipticalGradient(colors: [colours.heart, colours.heart.opacity(0)], center: .center, startRadiusFraction: 0, endRadiusFraction: 0.5))
                .frame(width: axes.width * 2.1, height: axes.height * 1.9)
                .offset(x: axes.width * (0.2 + 0.1 * sway), y: axes.height * 0.42 * form.belly - axes.height * 0.12 * form.rest)
                .opacity(isWarm ? 0 : 1)
            Ellipse()
                .fill(LinearGradient(colors: [colours.warm, colours.ember], startPoint: .top, endPoint: .bottom))
                .frame(width: axes.width * 2.2, height: axes.height * 2.2)
                .offset(x: form.apart)
                .opacity(isWarm ? 1 : 0)
        }
        .frame(height: 0)
        .offset(y: form.y)
    }
}

/// The window it hangs in front of, seen on its skin.
private struct DropGleam: View {
    let form: DropForm

    var body: some View {
        let axes = form.axes
        ZStack {
            ForEach(form.split > 0.4 ? [-1.0, 1.0] : [0.0], id: \.self) { half in
                ZStack {
                    Crescent()
                        .fill(LinearGradient(colors: [.white.opacity(0.95), .white.opacity(0.1)], startPoint: .topLeading, endPoint: .bottomTrailing))
                        .frame(width: axes.width * 0.86, height: axes.height * 0.86)
                        .blur(radius: 0.7)
                        .offset(x: -axes.width * 0.4, y: -axes.height * 0.4)
                    Ellipse()
                        .fill(.white.opacity(0.5))
                        .frame(width: axes.width * 0.34, height: axes.height * 0.1)
                        .blur(radius: 2.5)
                        .rotationEffect(.degrees(-30))
                        .offset(x: axes.width * 0.46, y: axes.height * 0.72 * form.belly)
                }
                .scaleEffect(form.part)
                .offset(x: half * form.apart)
            }
        }
        .frame(height: 0)
        .offset(y: form.y)
    }
}

/// A thin sickle along the upper left of a circle.
private struct Crescent: Shape {
    func path(in rect: CGRect) -> Path {
        let point = { (degrees: Double, far: Double) in
            CGPoint(x: rect.maxX + rect.width * far * cos(degrees * .pi / 180), y: rect.maxY + rect.height * far * sin(degrees * .pi / 180))
        }
        return Path { path in
            path.move(to: point(198, 0.95))
            for degrees in stride(from: 200.0, through: 256, by: 4) { path.addLine(to: point(degrees, 0.95)) }
            path.addQuadCurve(to: point(198, 0.95), control: point(227, 0.79))
            path.closeSubpath()
        }
    }
}

private struct DropSign: View {
    let phase: Phase
    let form: DropForm
    @Environment(\.lettering) private var lettering

    var body: some View {
        let isHanging = phase == .idle || phase == .listening
        Sign(phase.glyph)
            .font(lettering.font(Cut(.rounded, .title, .bold), points: min(form.axes.width, form.axes.height * 1.25) * (isHanging ? 0.62 : 0.78)))
            .foregroundStyle(.white)
            .shadow(color: Shade(0x00302C, opacity: 0.4).color, radius: 4, y: 1.5)
            .contentTransition(.symbolEffect(.replace))
            .frame(height: 0)
            .offset(x: form.apart, y: form.y + form.axes.height * (isHanging ? 0.04 : -0.36 * form.rest))
            .accessibilityHidden(true)
    }
}
