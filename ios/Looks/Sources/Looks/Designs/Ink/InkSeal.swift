import SwiftUI

/// The seal: the one thing on the page that is not ink, because it waits for the owner. Paper shows through its sign.
struct InkSeal: View {
    @Environment(\.lettering) private var lettering

    var body: some View {
        Fitted { side in
            Group {
                if side >= 100 {
                    InkCut(corner: side * 0.11, specks: 0).fill(.signal).mask { InkContact() }
                } else {
                    // a small print is clean, and its sign is as large as it can be
                    InkCut(corner: side * 0.15, specks: side >= 40 ? 9 : 0).fill(.signal)
                }
            }
            .overlay {
                // higher than the seal with its line, so it must not have a say in the size
                Text(verbatim: "?")
                    .font(lettering.font(Cut(.paper, .largeTitle, .heavy), points: side * (side >= 40 ? 0.84 : 0.94)))
                    .foregroundStyle(.ground)
                    .accessibilityHidden(true)
            }
        }
        .aspectRatio(1, contentMode: .fit)
    }
}

/// Where a stamp touched the paper. It never reaches every point.
private struct InkContact: View {
    var body: some View {
        if let print = Self.print { Image(decorative: print, scale: 3).resizable(resizingMode: .tile) }
    }

    private static let print: CGImage? = {
        let side = 384
        let touch = 0.5 * InkPlane.hills(side: side, count: 26, seed: 32) + 0.5 * InkPlane.hills(side: side, count: 110, seed: 33) + 0.05 * InkPlane.grain(side: side)
        return touch.through(InkCurve(over: 0...1) { touch in 0.92 * InkCurve.rise(0.10, 0.19, touch) + 0.08 * InkCurve.rise(0.3, 0.6, touch) }).picture(in: 0x000000)
    }()
}
