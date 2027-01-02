#if os(macOS)
import AppKit
import Looks
import SwiftUI

/// Lays views out without drawing them, to find out where things end up and how large they are.
@MainActor
public enum Survey {
    /// How high a view becomes in this width.
    public static func height(of view: some View, width: CGFloat) -> CGFloat {
        let host = NSHostingView(rootView: view.frame(width: width).fixedSize(horizontal: false, vertical: true))
        return host.fittingSize.height
    }

    /// How wide a view would like to be.
    public static func width(of view: some View) -> CGFloat { NSHostingView(rootView: view.fixedSize()).fittingSize.width }
}

/// The colours of a picture, to be asked point by point.
public struct Pixels {
    private let bytes: [UInt8]
    private let width: Int
    private let height: Int
    private let scale: CGFloat

    public init?(_ image: CGImage, scale: CGFloat) {
        guard let data = image.dataProvider?.data as Data? else { return nil }
        bytes = [UInt8](data)
        width = image.width
        height = image.height
        self.scale = scale
    }

    /// Red, green and blue of a sample every few points, each 0...1. A sample is what lies behind one stroke of a letter and around it, five
    /// points wide: a star of less than a point, which every graphics chip puts elsewhere, hides no letter.
    public func samples(in area: CGRect, every step: CGFloat) -> [[Double]] {
        stride(from: area.minY, to: area.maxY, by: step).flatMap { y in stride(from: area.minX, to: area.maxX, by: step).compactMap { x in mean(x, y) } }
    }

    private func mean(_ x: CGFloat, _ y: CGFloat) -> [Double]? {
        let side = Int(5 * scale), left = Int(x * scale), top = Int(y * scale)
        let columns = max(0, left)..<max(0, left, min(width, left + side)), rows = max(0, top)..<max(0, top, min(height, top + side))
        guard !columns.isEmpty, !rows.isEmpty else { return nil }
        var (blue, green, red) = (0, 0, 0)
        for row in rows {
            // counted by hand, because tests are built without optimisation, where every step through a lazy sequence costs several calls
            var start = (row * width + columns.lowerBound) * 4
            let end = start + columns.count * 4
            while start < end {
                // the camera writes blue, green, red
                blue += Int(bytes[start])
                green += Int(bytes[start + 1])
                red += Int(bytes[start + 2])
                start += 4
            }
        }
        return [red, green, blue].map { Double($0) / Double(255 * columns.count * rows.count) }
    }
}
#endif
