import SwiftUI

/// The bars of a voice, each a dab of the brush.
struct InkVoice: Shape {
    /// Where each bar stands and how high it is, as parts of the side.
    let bars: [(x: CGFloat, height: CGFloat)]

    /// Beside the camera they stand alone, in the drop there is room for fewer.
    static let alone = InkVoice(bars: [(0.13, 0.28), (0.315, 0.62), (0.50, 0.80), (0.685, 0.50), (0.87, 0.28)])
    static let inDrop = InkVoice(bars: [(0.23, 0.26), (0.41, 0.60), (0.59, 0.44), (0.77, 0.24)])

    func path(in rect: CGRect) -> Path {
        Path { path in
            for bar in bars {
                let dab = InkTouch(.init(bar.x + 0.010, 0.555 - bar.height / 2, 0.115), .init(bar.x, 0.5, 0.115), .init(bar.x - 0.008, 0.46 + bar.height / 2, 0.075))
                path.addPath(dab.path(in: rect))
            }
        }
    }
}

/// The drop while somebody speaks to it, with the bars of the voice cut out.
struct InkHeard: Shape {
    let fingers: Int

    func path(in rect: CGRect) -> Path {
        let side = min(rect.width, rect.height)
        return InkBlob(reach: 0.34, fingers: fingers).path(in: rect).subtracting(InkVoice.inDrop.path(in: rect.insetBy(dx: side * 0.13, dy: side * 0.13)))
    }
}
