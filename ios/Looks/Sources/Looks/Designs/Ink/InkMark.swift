import SwiftUI

/// The other side of the camera: what the brush is doing. It has 24 points.
struct InkMark: View {
    let flight: Flight

    var body: some View {
        switch flight.phase {
        case .idle: Sign(.microphone).typeset(\.heading).foregroundStyle(.ink)
        case .listening: InkVoice.alone.foregroundStyle(.ink)
        case .working: InkEnso(round: 0.66, hairs: 5, breadth: 0.19).fill(.ink).scaleEffect(x: -1).turning(every: 1.3, isOn: true).padding(1.5)
        case .asking: InkEnso(round: 0.80, hairs: 5, breadth: 0.19).fill(.ink).padding(1.5)
        case .landed: InkTouch(.init(0.13, 0.53, 0.14), .init(0.25, 0.64, 0.16), .init(0.39, 0.80, 0.13), .init(0.58, 0.48, 0.12), .init(0.88, 0.17, 0.05)).fill(.ink)
        case .failed:
            ZStack {
                InkTouch(.init(0.51, 0.15, 0.22), .init(0.50, 0.34, 0.19), .init(0.485, 0.60, 0.08)).fill(.ink)
                InkTouch(.init(0.475, 0.86, 0.19), .init(0.495, 0.862, 0.19)).fill(.ink)
            }
        }
    }
}

/// The bars of a voice, each a dab of the brush.
struct InkVoice: View {
    /// Where each bar stands and how high it is, as parts of the side.
    let bars: [(x: CGFloat, height: CGFloat)]

    /// Beside the camera they stand alone, in the drop there is room for fewer.
    static let alone = InkVoice(bars: [(0.13, 0.28), (0.315, 0.62), (0.50, 0.80), (0.685, 0.50), (0.87, 0.28)])
    static let inDrop = InkVoice(bars: [(0.23, 0.26), (0.41, 0.60), (0.59, 0.44), (0.77, 0.24)])

    var body: some View {
        ZStack {
            ForEach(bars, id: \.x) { bar in
                InkTouch(.init(bar.x + 0.010, 0.555 - bar.height / 2, 0.115), .init(bar.x, 0.5, 0.115), .init(bar.x - 0.008, 0.46 + bar.height / 2, 0.075))
            }
        }
    }
}
