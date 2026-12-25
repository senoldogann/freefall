import SwiftUI

/// What the drop throws on the ground: a shadow, and in it the light that came through.
struct DropShadow: View {
    let form: DropForm
    let height: Double
    let colours: DropColours

    var body: some View {
        let axes = form.axes, ground = height - DropForm.margin
        let nearness = 1 - min(max((ground - form.y - axes.height) / 260, 0), 1)
        Ellipse()
            .fill(colours.shadow)
            .frame(width: axes.width * 2 * (0.86 + 0.24 * nearness) + form.apart * 2, height: 24)
            .blur(radius: 9)
            .overlay { Ellipse().fill(colours.caustic).frame(width: axes.width * 0.95, height: 8).blur(radius: 4).opacity(1 - form.rest) }
            .opacity(0.3 + 0.7 * nearness)
            .frame(height: 0)
            .offset(y: ground + 3)
    }
}

/// Where it will land: a ring that opens as the drop comes closer, and the ripples afterwards.
struct DropRings: View {
    let phase: Phase
    let nearness: Double
    let colours: DropColours
    @Environment(\.look) private var look

    var body: some View {
        GeometryReader { area in
            let isDown = phase == .landed || phase == .failed
            let widest = min(area.size.width * 0.9, 400)
            ForEach(0..<3) { index in
                let step = Double(index)
                let size = widest * (isDown ? 0.62 + 0.19 * step : 0.2 + 0.36 * nearness + 0.1 * step)
                Ellipse()
                    .stroke(colours.ring, lineWidth: isDown ? 1.6 : 1.2)
                    .frame(width: size, height: size * 0.19)
                    .opacity(isDown ? 0.8 - 0.25 * step : phase == .working ? 0.75 - 0.22 * step : 0)
                    .position(x: area.size.width / 2, y: area.size.height - DropForm.margin + 3)
            }
        }
        .animation(look.motion.settle, value: phase)
        .animation(look.motion.settle, value: nearness)
    }
}

/// What jumped off when it came down badly.
struct DropSplash: View {
    let phase: Phase
    let colours: DropColours
    @Environment(\.look) private var look

    private static let bits: [(x: Double, y: Double, size: Double)] = [(-138, 74, 17), (-96, 118, 10), (108, 108, 14), (150, 66, 10), (128, 30, 18)]

    var body: some View {
        GeometryReader { area in
            let isBroken = phase == .failed, ground = area.size.height - DropForm.margin
            // on a small stage they stay below the ceiling
            let most = min(1, (ground - DropForm.ceiling) / 190)
            ForEach(Self.bits.indices, id: \.self) { index in
                let bit = Self.bits[index]
                Circle()
                    .fill(LinearGradient(colors: [colours.warm, colours.ember], startPoint: .top, endPoint: .bottom).shadow(.inner(color: colours.rim, radius: 2, x: 1, y: 2)))
                    .frame(width: bit.size, height: bit.size)
                    .scaleEffect(isBroken ? 1 : 0.1)
                    .opacity(isBroken ? 1 : 0)
                    .position(x: area.size.width / 2 + (isBroken ? bit.x * most : 0), y: ground - (isBroken ? bit.y * most : 12))
            }
        }
        .animation(look.motion.settle, value: phase)
    }
}
