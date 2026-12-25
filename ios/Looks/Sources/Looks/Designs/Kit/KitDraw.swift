import SwiftUI

/// Shared drawing of the 2027 looks: waves, rings, glass and the sign of the phase. Drawn from `Flight`, never from a clock of its own.
enum KitDraw {
    static func energy(_ flight: Flight) -> Double {
        switch flight.phase {
        case .listening: 0.28 + flight.level * 0.72
        case .working: 0.55
        case .asking: 0.4
        case .idle: 0.18
        case .landed, .failed: 0.12
        }
    }

    static func spin(_ flight: Flight, period: Double) -> Double {
        flight.time.truncatingRemainder(dividingBy: period) / period
    }

    /// A line through the points that `point` gives for 0...1.
    static func line(steps: Int, through point: (Double) -> CGPoint) -> Path {
        Path { $0.addLines((0...steps).map { point(Double($0) / Double(steps)) }) }
    }

    /// A colour that comes out of nothing at both ends of the width, so that a wave has no cut edge.
    static func fading(_ color: Color, over width: CGFloat) -> GraphicsContext.Shading {
        let stops: [Gradient.Stop] = [.init(color: color.opacity(0), location: 0), .init(color: color, location: 0.14), .init(color: color, location: 0.86), .init(color: color.opacity(0), location: 1)]
        return .linearGradient(Gradient(stops: stops), startPoint: .zero, endPoint: CGPoint(x: width, y: 0))
    }
}

/// The sign of the phase, silent for VoiceOver because the stage already says what it is.
struct KitPhaseSign: View {
    let flight: Flight
    var cut = Cut(.sanFrancisco, .title, .bold)
    var scale: CGFloat = 0.28
    /// The colour that can be read on what lies behind the sign: `.onSignal` only where that is filled with the signal.
    var ink: Ink = .ink
    /// Whether the drawing behind gives way around the sign. Lines that run through it make it hard to tell.
    var isCleared = false
    @Environment(\.lettering) private var lettering
    @Environment(\.colors) private var colors
    @Environment(\.isEmblem) private var isEmblem

    var body: some View {
        Fitted { side in
            let points = max(side * scale, 18)
            Sign(flight.phase.glyph)
                .font(lettering.font(cut, points: points))
                .foregroundStyle(ink)
                .contentTransition(.symbolEffect(.replace))
                .background {
                    if isCleared {
                        RadialGradient(colors: [colors.ground, colors.ground, colors.ground.opacity(0)], center: .center, startRadius: points * 0.5, endRadius: points * 1.6)
                            .frame(width: points * 3.2, height: points * 3.2)
                    }
                }
        }
        .opacity(isEmblem ? 0 : 1)
        .accessibilityHidden(true)
    }
}

/// The talk button of a look that is a place and not a thing: clear glass over whatever lies behind it, as Apple keeps it for controls
/// on rich pictures.
struct KitTalk: View {
    let flight: Flight
    var size: CGFloat = 92
    @Environment(\.accessibilityReduceTransparency) private var isOpaque

    var body: some View {
        KitPhaseSign(flight: flight, scale: 0.42)
            .frame(width: size, height: size)
            .glassEffect(isOpaque ? .regular.interactive() : .clear.interactive(), in: .circle)
            .scaleEffect(flight.isPressed ? 0.94 : 1)
    }
}

/// Draws a shader over more room than the stage has, so that nothing of it is cut. It does not take part in the layout.
struct KitLight: View {
    let shader: Shader
    /// How much farther it reaches than the stage.
    var beyond = EdgeInsets(top: 75, leading: 20, bottom: 75, trailing: 20)

    var body: some View {
        GeometryReader { area in
            Rectangle()
                .fill(shader)
                .frame(width: area.size.width + beyond.leading + beyond.trailing, height: area.size.height + beyond.top + beyond.bottom)
                .offset(x: -beyond.leading, y: -beyond.top)
        }
        .accessibilityHidden(true)
    }
}

/// Concentric rings that swell with the voice, never beyond their place.
struct KitRings: View {
    let flight: Flight
    var count = 3
    @Environment(\.colors) private var colors

    var body: some View {
        let energy = KitDraw.energy(flight)
        let widest = max(0.7 + CGFloat(count - 1) * 0.14, 1)
        Fitted { side in
            ZStack {
                ForEach(0..<count, id: \.self) { index in
                    let grow = (0.62 + CGFloat(index) * 0.14 + CGFloat(energy) * 0.08) / widest
                    Circle()
                        .strokeBorder(colors.signal.opacity(0.18 + energy * 0.22 - Double(index) * 0.05), lineWidth: 1.5 + energy * 2)
                        .frame(width: side * grow, height: side * grow)
                }
            }
        }
        .accessibilityHidden(true)
    }
}

/// A glass sphere, lit from the upper left.
struct KitOrb: View {
    let flight: Flight
    let fill: Color
    let rim: Color
    let edge: Color
    /// White, whatever the scheme is: light on glass is never dark.
    private let light = Shade(0xFFFFFF, opacity: 1).color

    var body: some View {
        Fitted { side in
            let pulse = 0.86 + KitDraw.energy(flight) * 0.08
            ZStack {
                Circle()
                    .fill(
                        RadialGradient(colors: [light.opacity(0.5), fill, edge], center: UnitPoint(x: 0.34, y: 0.28), startRadius: 0, endRadius: side * 0.62)
                    )
                    .overlay {
                        Circle().strokeBorder(rim.opacity(0.55), lineWidth: 1.2)
                    }
                    .overlay(alignment: .topLeading) {
                        Ellipse()
                            .fill(light.opacity(0.45))
                            .frame(width: side * 0.28, height: side * 0.14)
                            .rotationEffect(.degrees(-28))
                            .offset(x: side * 0.18, y: side * 0.16)
                            .blur(radius: 1)
                    }
                    .frame(width: side * pulse, height: side * pulse)
                    .shadow(color: fill.opacity(0.35), radius: side * 0.08, y: side * 0.04)
            }
        }
    }
}

/// Bars of a voice, tallest in the middle.
struct KitBars: View {
    let flight: Flight
    var count = 17
    @Environment(\.colors) private var colors

    var body: some View {
        let energy = KitDraw.energy(flight)
        GeometryReader { area in
            HStack(alignment: .center, spacing: max(area.size.width / CGFloat(count) * 0.28, 2)) {
                ForEach(0..<count, id: \.self) { index in
                    let mid = Double(count - 1) / 2
                    let fall = 1 - abs(Double(index) - mid) / mid
                    let wobble = flight.phase == .listening || flight.phase == .working ? 0.18 * sin(flight.time * 6 + Double(index) * 0.7) : 0
                    let height = max(area.size.height * CGFloat((0.18 + fall * 0.82) * energy + wobble), 4)
                    Capsule()
                        .fill(index > count / 3 && index < 2 * count / 3 ? colors.signal : colors.soft.opacity(0.55))
                        .frame(width: max(area.size.width / CGFloat(count) * 0.42, 3), height: height)
                }
            }
            .frame(width: area.size.width, height: area.size.height)
        }
        .accessibilityHidden(true)
    }
}

/// A hairline acoustic wave across the width.
struct KitWave: View {
    let flight: Flight
    var waves = 2.2
    @Environment(\.colors) private var colors

    var body: some View {
        let energy = KitDraw.energy(flight)
        Canvas { context, size in
            let path = KitDraw.line(steps: 180) { t in
                CGPoint(x: t * size.width, y: size.height / 2 + sin((t * waves + KitDraw.spin(flight, period: 3.2)) * .pi * 2) * size.height * 0.32 * energy)
            }
            context.stroke(path, with: KitDraw.fading(colors.signal, over: size.width), lineWidth: 1.6)
        }
        .accessibilityHidden(true)
    }
}

/// A sculptural ribbon, used by Obsidian and Mercury.
struct KitRibbon: View {
    let flight: Flight
    var colors: [Color]

    var body: some View {
        let energy = KitDraw.energy(flight)
        Canvas { context, size in
            for (index, color) in colors.enumerated() {
                let path = KitDraw.line(steps: 96) { t in
                    let sway = sin((t * 2.4 + KitDraw.spin(flight, period: 4.4) + Double(index) * 0.18) * .pi * 2)
                    // wide in the middle and closed at both ends, like a skein
                    let width = size.width * (0.16 + energy * 0.12) * sin(t * .pi)
                    return CGPoint(x: size.width / 2 + sway * width, y: size.height * (0.06 + t * 0.88))
                }
                context.stroke(path, with: .color(color.opacity(0.9)), style: StrokeStyle(lineWidth: 10 - CGFloat(index) * 2, lineCap: .round))
            }
        }
        .overlay { KitPhaseSign(flight: flight, scale: 0.16, isCleared: true) }
        .accessibilityHidden(true)
    }
}

/// Horizontal speaker slats.
struct KitLouvers: View {
    var count = 11
    @Environment(\.colors) private var colors

    var body: some View {
        VStack(spacing: 7) {
            ForEach(0..<count, id: \.self) { _ in
                Capsule().fill(colors.soft.opacity(0.45)).frame(height: 3)
            }
        }
        .padding(.horizontal, 18)
        .accessibilityHidden(true)
    }
}

/// A warm VU strip.
struct KitVU: View {
    let flight: Flight
    var count = 8
    @Environment(\.colors) private var colors

    var body: some View {
        let lit = Int((KitDraw.energy(flight) * Double(count)).rounded())
        HStack(spacing: 6) {
            ForEach(0..<count, id: \.self) { index in
                RoundedRectangle(cornerRadius: 3, style: .continuous)
                    .fill(index < lit ? colors.signal : colors.quiet)
                    .frame(height: 18)
            }
        }
        .accessibilityHidden(true)
    }
}

/// Guilloché rings of a watch dial.
struct KitGuilloche: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        Fitted { side in
            ZStack {
                ForEach(0..<8, id: \.self) { index in
                    Circle()
                        .strokeBorder(colors.line.opacity(0.7), lineWidth: 0.8)
                        .frame(width: side * (0.28 + CGFloat(index) * 0.08), height: side * (0.28 + CGFloat(index) * 0.08))
                }
                Circle()
                    .trim(from: 0, to: 0.18 + KitDraw.energy(flight) * 0.7)
                    .stroke(colors.signal, style: StrokeStyle(lineWidth: 5, lineCap: .round))
                    .rotationEffect(.degrees(-90 + KitDraw.spin(flight, period: flight.phase == .working ? 2.4 : 12) * 360))
                    .frame(width: side * 0.78, height: side * 0.78)
            }
        }
        .accessibilityHidden(true)
    }
}

/// Soft volumetric bands.
struct KitBands: View {
    let flight: Flight
    var tint: Color

    var body: some View {
        let energy = KitDraw.energy(flight)
        Canvas { context, size in
            for band in 0..<5 {
                let path = KitDraw.line(steps: 120) { t in
                    let sway = sin((t * 1.6 + Double(band) * 0.3 + KitDraw.spin(flight, period: 5)) * .pi * 2)
                    return CGPoint(x: t * size.width, y: size.height * (0.28 + Double(band) * 0.1 + sway * 0.08 * (0.6 + energy)))
                }
                context.stroke(path, with: KitDraw.fading(tint.opacity(0.18 + Double(band) * 0.08), over: size.width), lineWidth: 18 - CGFloat(band) * 2)
            }
        }
        .accessibilityHidden(true)
    }
}
