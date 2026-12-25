import SwiftUI

/// Light falls from dot to dot down to the red one. iOS turns things but moves nothing, so it is the edge of a wheel: far from
/// its middle its spokes go straight down.
struct DotsFalling: View {
    let picture: DotsPicture

    private static let spokes = 8
    /// How bright a spoke is from its end to its front.
    private static let beam = [(0.0, 0.0), (0.15, 0.0), (0.8, 1.0), (0.88, 1.0), (1.0, 0.0)]

    var body: some View {
        Fitted { side in
            Lit(picture: picture) {
                Circle()
                    .fill(AngularGradient(stops: stops, center: .center, angle: .degrees(24)))
                    .frame(width: side * 4.2, height: side * 4.2)
                    .turning(every: 0.85 * Double(Self.spokes), isOn: true)
                    .offset(x: side * -1.5)
                    .frame(width: side, height: side)
            }
        }
    }

    private var stops: [Gradient.Stop] {
        (0..<Self.spokes).flatMap { spoke in
            Self.beam.map { Gradient.Stop(color: .black.opacity($0.1), location: (Double(spoke) + $0.0) / Double(Self.spokes)) }
        }
    }
}

/// Light runs around the red dot.
struct DotsCircling: View {
    let picture: DotsPicture

    private static let comet = Gradient(stops: [(0.0, 0.0), (0.9, 1.0), (1.0, 0.0)].map { Gradient.Stop(color: .black.opacity($0.1), location: $0.0) })

    var body: some View {
        Lit(picture: picture) { Circle().fill(AngularGradient(gradient: Self.comet, center: .center)).turning(every: 1.2, isOn: true) }
    }
}

/// White dots that are bright where the light is. The red one always is.
private struct Lit<Light: View>: View {
    let picture: DotsPicture
    @ViewBuilder let light: Light

    var body: some View {
        ZStack {
            DotsField(picture: picture.white, margin: DotsField.closeMargin).opacity(0.3)
            DotsField(picture: picture.white, margin: DotsField.closeMargin).mask { light }
            DotsField(picture: picture.redOnly, margin: DotsField.closeMargin)
        }
    }
}
