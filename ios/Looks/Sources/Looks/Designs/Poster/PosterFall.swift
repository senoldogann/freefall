import SwiftUI

/// Arrow after arrow falls through the block: cut out of it above its edge, solid below. iOS lets nothing move here but a view
/// that turns round its centre, so the arrows sit on the rim of a large wheel to the left, of which only this place is seen.
struct PosterFall: View {
    /// How far down the block reaches, 0...1.
    let block: Double
    let side: CGFloat

    var body: some View {
        ZStack {
            Rectangle().fill(.signal)
                .overlay { PosterWheel(side: side).foregroundStyle(.onSignal) }
                .mask(alignment: .top) { Rectangle().frame(height: side * block) }
            PosterWheel(side: side).foregroundStyle(.signal)
                .mask(alignment: .bottom) { Rectangle().frame(height: side * (1 - block)) }
        }
        .frame(width: side, height: side)
    }
}

private struct PosterWheel: View {
    let side: CGFloat

    /// The more there are, the straighter they fall, but the larger is the wheel that iOS has to turn.
    private static let arrows = 18
    /// How many fall in a second.
    private static let pace = 1.4

    var body: some View {
        let radius = side * CGFloat(Self.arrows) / (2 * .pi)
        ZStack {
            ForEach(0..<Self.arrows, id: \.self) { arrow in
                PosterArrow()
                    .frame(width: side * 0.62, height: side * 0.7)
                    .offset(x: radius)
                    .rotationEffect(.radians(Double(arrow) / Double(Self.arrows) * 2 * .pi))
            }
        }
        .frame(width: 2 * radius + side, height: 2 * radius + side)
        .turning(every: Double(Self.arrows) / Self.pace, isOn: true)
        .offset(x: -radius)
        .frame(width: side, height: side)
    }
}
