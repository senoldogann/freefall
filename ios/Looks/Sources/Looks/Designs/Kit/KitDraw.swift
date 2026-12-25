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
}

/// The sign of the phase, silent for VoiceOver because the stage already says what it is.
struct KitPhaseSign: View {
    let flight: Flight
    var cut = Cut(.sanFrancisco, .title, .bold)
    var scale: CGFloat = 0.28
    @Environment(\.lettering) private var lettering

    var body: some View {
        Fitted { side in
            Sign(flight.phase.glyph)
                .font(lettering.font(cut, points: max(side * scale, 18)))
                .foregroundStyle(flight.phase == .idle ? .ink : .onSignal)
                .contentTransition(.symbolEffect(.replace))
        }
        .accessibilityHidden(true)
    }
}

/// Concentric rings that swell with the voice.
struct KitRings: View {
    let flight: Flight
    var count = 3
    @Environment(\.colors) private var colors

    var body: some View {
        let energy = KitDraw.energy(flight)
        Fitted { side in
            ZStack {
                ForEach(0..<count, id: \.self) { index in
                    let grow = 0.62 + CGFloat(index) * 0.14 + CGFloat(energy) * 0.08
                    Circle()
                        .strokeBorder(colors.signal.opacity(0.18 + energy * 0.22 - Double(index) * 0.05), lineWidth: 1.5 + energy * 2)
                        .frame(width: side * grow, height: side * grow)
                }
            }
        }
        .accessibilityHidden(true)
    }
}

/// A glass sphere with a highlight and a core.
struct KitOrb: View {
    let flight: Flight
    var fill: Color
    var rim: Color
    @Environment(\.colors) private var colors

    var body: some View {
        Fitted { side in
            let pulse = 0.86 + KitDraw.energy(flight) * 0.08
            ZStack {
                Circle()
                    .fill(
                        RadialGradient(colors: [rim.opacity(0.95), fill, fill.opacity(0.7)], center: UnitPoint(x: 0.34, y: 0.28), startRadius: 0, endRadius: side * 0.62)
                    )
                    .overlay {
                        Circle().strokeBorder(rim.opacity(0.55), lineWidth: 1.2)
                    }
                    .overlay(alignment: .topLeading) {
                        Ellipse()
                            .fill(colors.ink.opacity(0.28))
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
            var path = Path()
            let mid = size.height / 2
            path.move(to: CGPoint(x: 0, y: mid))
            for x in stride(from: 0.0, through: size.width, by: 2) {
                let t = x / size.width
                let y = mid + sin((t * waves + KitDraw.spin(flight, period: 3.2)) * .pi * 2) * size.height * 0.32 * energy
                path.addLine(to: CGPoint(x: x, y: y))
            }
            context.stroke(path, with: .color(colors.signal), lineWidth: 1.6)
        }
        .accessibilityHidden(true)
    }
}

/// A sculptural ribbon, used by Obsidian and Mercury.
struct KitRibbon: View {
    let flight: Flight
    var colors: [Color]
    @Environment(\.colors) private var palette

    var body: some View {
        let energy = KitDraw.energy(flight)
        Canvas { context, size in
            let midX = size.width / 2
            for (index, color) in colors.enumerated() {
                var path = Path()
                let shift = Double(index) * 0.18
                path.move(to: CGPoint(x: midX, y: size.height * 0.08))
                for step in 0...48 {
                    let t = Double(step) / 48
                    let sway = sin((t * 2.4 + KitDraw.spin(flight, period: 4.4) + shift) * .pi * 2)
                    let x = midX + sway * size.width * (0.16 + energy * 0.12) + CGFloat(index - 1) * 10
                    let y = size.height * (0.08 + t * 0.84)
                    path.addLine(to: CGPoint(x: x, y: y))
                }
                context.stroke(path, with: .color(color.opacity(0.9)), style: StrokeStyle(lineWidth: 10 - CGFloat(index) * 2, lineCap: .round))
            }
        }
        .overlay {
            KitPhaseSign(flight: flight, scale: 0.16)
                .foregroundStyle(palette.ink)
        }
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
    @Environment(\.colors) private var colors

    var body: some View {
        let energy = KitDraw.energy(flight)
        Canvas { context, size in
            for band in 0..<5 {
                var path = Path()
                let y0 = size.height * (0.28 + CGFloat(band) * 0.1)
                path.move(to: CGPoint(x: 0, y: y0))
                for x in stride(from: 0.0, through: size.width, by: 3) {
                    let t = x / size.width
                    let y = y0 + sin((t * 1.6 + Double(band) * 0.3 + KitDraw.spin(flight, period: 5)) * .pi * 2) * size.height * 0.08 * (0.6 + energy)
                    path.addLine(to: CGPoint(x: x, y: y))
                }
                context.stroke(path, with: .color(tint.opacity(0.18 + Double(band) * 0.08)), style: StrokeStyle(lineWidth: 18 - CGFloat(band) * 2, lineCap: .round))
            }
        }
        .overlay { colors.ground.opacity(0) }
        .accessibilityHidden(true)
    }
}
