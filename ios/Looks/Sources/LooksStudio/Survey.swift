#if os(macOS)
import AppKit
import Looks
import SwiftUI

/// Lays views out without drawing them, to find out where things end up and how large they are.
@MainActor
public enum Survey {
    /// Where each part of the main screen lies, in points of the phone. A part that was placed twice is there twice.
    public static func parts(of state: HomeState, wearing taste: Taste, at textSize: DynamicTypeSize, on model: Model) -> [HomePart: [CGRect]] {
        parts(of: HomeScreen(state: state, level: { Samples.level }, actions: .none), wearing: taste, at: textSize, on: model)
    }

    /// The same with a long answer unfolded.
    public static func parts(ofUnfolded state: HomeState, wearing taste: Taste, at textSize: DynamicTypeSize, on model: Model) -> [HomePart: [CGRect]] {
        parts(of: HomeScreen(unfolded: state), wearing: taste, at: textSize, on: model)
    }

    private static func parts(of home: HomeScreen, wearing taste: Taste, at textSize: DynamicTypeSize, on model: Model) -> [HomePart: [CGRect]] {
        let found = Found()
        let screen = Phone(model) { home.wearing(taste) }
            .environment(\.frozenTime, Samples.time)
            .dynamicTypeSize(textSize)
            .overlayPreferenceValue(PlacedParts.self) { parts in
                GeometryReader { screen in
                    let _ = found.parts = parts.mapValues { $0.map { screen[$0] } }
                    // with nothing inside, the reader would not be asked for its content
                    Color.clear
                }
            }
        lay(out: screen, in: model.size)
        return found.parts
    }

    /// How high a view becomes in this width.
    public static func height(of view: some View, width: CGFloat) -> CGFloat {
        let host = NSHostingView(rootView: view.frame(width: width).fixedSize(horizontal: false, vertical: true))
        return host.fittingSize.height
    }

    /// How wide a view would like to be.
    public static func width(of view: some View) -> CGFloat { NSHostingView(rootView: view.fixedSize()).fittingSize.width }

    private static let app: Void = {
        // a Mac that takes itself for one with a mouse gives every page a scroll bar of 17 points, which no iPhone has
        let given = UserDefaults.standard.volatileDomain(forName: UserDefaults.argumentDomain)
        UserDefaults.standard.setVolatileDomain(given.merging(["AppleShowScrollBars": "WhenScrolling"]) { _, ours in ours }, forName: UserDefaults.argumentDomain)
        NSApplication.shared.setActivationPolicy(.prohibited)
    }()

    private static func lay(out view: some View, in size: CGSize) {
        _ = app
        let host = NSHostingView(rootView: view)
        host.frame = CGRect(origin: .zero, size: size)
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: true)
        window.isReleasedWhenClosed = false
        window.contentView = host
        host.layoutSubtreeIfNeeded()
    }

    private final class Found { var parts: [HomePart: [CGRect]] = [:] }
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
