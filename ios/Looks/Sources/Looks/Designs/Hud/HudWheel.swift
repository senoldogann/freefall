import SwiftUI

/// Strokes that go by without end. In the Dynamic Island nothing goes on by itself but turning, so they sit on the rim of a wheel
/// that is far larger than what is seen of it. It takes no room and is seen where it is put.
struct HudWheel: View {
    /// A few strokes that follow each other round the whole rim, each as it lies while it is seen.
    let strokes: [HudStroke]
    /// From one to the next, in points and in seconds.
    let step: CGFloat
    let beat: Double
    let pen: CGFloat
    /// The left edge of a wheel goes up, the upper one to the right.
    let isUpper: Bool

    private static let radius: CGFloat = 120

    var body: some View {
        let rounds = Int((2 * .pi * Self.radius / step / CGFloat(strokes.count)).rounded()), count = rounds * strokes.count
        let hub = isUpper ? CGSize(width: 0, height: Self.radius) : CGSize(width: Self.radius, height: 0)
        HudRim(strokes: strokes, count: count, hub: hub)
            .stroke(.signal, lineWidth: pen)
            .frame(width: Self.radius * 2, height: Self.radius * 2)
            .turning(every: Double(count) * beat, isOn: true)
            .offset(hub)
            .frame(width: 0, height: 0)
    }
}

struct HudStroke {
    let from: CGPoint
    let to: CGPoint
}

private struct HudRim: Shape {
    let strokes: [HudStroke]
    let count: Int
    /// The way from where the strokes are seen to the middle of the wheel.
    let hub: CGSize

    func path(in rect: CGRect) -> Path {
        Path { path in
            for spoke in 0..<count {
                let turn = CGAffineTransform(translationX: rect.midX, y: rect.midY).rotated(by: CGFloat(spoke) / CGFloat(count) * 2 * .pi).translatedBy(x: -hub.width, y: -hub.height)
                let stroke = strokes[spoke % strokes.count]
                path.addLines([stroke.from.applying(turn), stroke.to.applying(turn)])
            }
        }
    }
}

/// A ladder whose rungs rise on both sides of the middle, out of the dark and into it.
struct HudRising: View {
    let lengths: [CGFloat]
    /// By how much the outer ends are higher, in points for each point of length.
    let slope: CGFloat
    /// From the middle to where the rungs begin.
    let gap: CGFloat
    let step: CGFloat
    let beat: Double
    let pen: CGFloat

    var body: some View {
        Color.clear
            .overlay {
                side(-1)
                side(1)
            }
            .mask { LinearGradient(stops: HudFade.stops, startPoint: .top, endPoint: .bottom) }
    }

    private func side(_ side: CGFloat) -> some View {
        HudWheel(strokes: lengths.map { HudStroke(from: .zero, to: CGPoint(x: side * $0, y: -$0 * slope)) }, step: step, beat: beat, pen: pen, isUpper: false)
            .offset(x: side * gap)
    }
}

/// A row of bars that passes from the left to the right. They stand on its lower edge.
struct HudPassing: View {
    let heights: [CGFloat]
    let step: CGFloat
    let beat: Double
    let pen: CGFloat

    var body: some View {
        Color.clear
            .overlay(alignment: .bottom) {
                HudWheel(strokes: heights.map { HudStroke(from: .zero, to: CGPoint(x: 0, y: -$0)) }, step: step, beat: beat, pen: pen, isUpper: true)
            }
            .mask { LinearGradient(stops: HudFade.stops, startPoint: .leading, endPoint: .trailing) }
    }
}

private enum HudFade {
    static let stops: [Gradient.Stop] = [.init(color: .clear, location: 0.02), .init(color: .black, location: 0.24), .init(color: .black, location: 0.76), .init(color: .clear, location: 0.98)]
}

/// How long the strokes are while somebody speaks, as parts of the longest. Any row will do that looks like speech.
enum HudSpeech {
    static func strokes(_ longest: CGFloat) -> [CGFloat] { [0.46, 1, 0.6, 0.84, 0.36, 0.72, 0.3, 0.92, 0.54, 0.78, 0.4, 0.66].map { longest * $0 } }
}
