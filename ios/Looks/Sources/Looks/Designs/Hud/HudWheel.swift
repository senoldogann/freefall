import SwiftUI

/// Strokes that go by without end. In the Dynamic Island nothing goes on by itself but turning, so they sit on the rim of a wheel
/// that is far larger than what is seen of it. It takes no room and is seen where it is put.
struct HudWheel: View {
    /// A wheel turns clockwise: its upper edge goes to the right, the right one down.
    enum Way { case right, down }

    /// A few strokes that follow each other round the whole rim, each as it lies while it is seen.
    let strokes: [HudStroke]
    let way: Way
    /// From one to the next, in points and in seconds.
    let step: CGFloat
    let beat: Double
    let pen: CGFloat

    private static let radius: CGFloat = 120

    var body: some View {
        let rounds = Int((2 * .pi * Self.radius / step / CGFloat(strokes.count)).rounded()), count = rounds * strokes.count
        HudRim(strokes: strokes, count: count, hub: hub)
            .stroke(.signal, lineWidth: pen)
            .frame(width: Self.radius * 2, height: Self.radius * 2)
            .turning(every: Double(count) * beat, isOn: true)
            .offset(hub)
            .frame(width: 0, height: 0)
    }

    /// The way from where the strokes are seen to the middle of the wheel.
    private var hub: CGSize {
        switch way {
        case .right: CGSize(width: 0, height: Self.radius)
        case .down: CGSize(width: -Self.radius, height: 0)
        }
    }
}

struct HudStroke {
    let points: [CGPoint]
}

private struct HudRim: Shape {
    let strokes: [HudStroke]
    let count: Int
    let hub: CGSize

    func path(in rect: CGRect) -> Path {
        Path { path in
            for spoke in 0..<count {
                let turn = CGAffineTransform(translationX: rect.midX, y: rect.midY).rotated(by: CGFloat(spoke) / CGFloat(count) * 2 * .pi).translatedBy(x: -hub.width, y: -hub.height)
                path.addLines(strokes[spoke % strokes.count].points.map { $0.applying(turn) })
            }
        }
    }
}

/// Angles that point down and fall.
struct HudFalling: View {
    /// Half as wide as an angle, and how high it is.
    let half: CGFloat
    let height: CGFloat
    let step: CGFloat
    let beat: Double
    let pen: CGFloat

    var body: some View {
        Color.clear
            .overlay {
                HudWheel(strokes: [HudStroke(points: [CGPoint(x: -half, y: -height / 2), CGPoint(x: 0, y: height / 2), CGPoint(x: half, y: -height / 2)])], way: .down, step: step, beat: beat, pen: pen)
            }
            .mask { HudFade(axis: .vertical) }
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
                HudWheel(strokes: heights.map { HudStroke(points: [.zero, CGPoint(x: 0, y: -$0)]) }, way: .right, step: step, beat: beat, pen: pen)
            }
            .mask { HudFade(axis: .horizontal) }
    }
}

/// What goes by comes out of the dark and goes into it.
private struct HudFade: View {
    let axis: Axis

    var body: some View {
        LinearGradient(
            stops: [.init(color: .clear, location: 0.02), .init(color: .black, location: 0.24), .init(color: .black, location: 0.76), .init(color: .clear, location: 0.98)],
            startPoint: axis == .vertical ? .top : .leading, endPoint: axis == .vertical ? .bottom : .trailing
        )
    }
}

/// How long the strokes are while somebody speaks, as parts of the longest. Any row will do that looks like speech.
enum HudSpeech {
    static func strokes(_ longest: CGFloat) -> [CGFloat] { [0.46, 1, 0.6, 0.84, 0.36, 0.72, 0.3, 0.92, 0.54, 0.78, 0.4, 0.66].map { longest * $0 } }
}
