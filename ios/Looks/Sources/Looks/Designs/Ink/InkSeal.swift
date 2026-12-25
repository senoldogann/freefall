import SwiftUI

/// The seal: the one thing on the page that is not ink, because it waits for the owner. The sign is cut out of it.
struct InkSeal: View {
    @Environment(\.lettering) private var lettering

    var body: some View {
        Fitted { side in
            // a small print is clean, and its sign is as large as it can be
            let isLarge = side >= 40
            Group {
                if isLarge { InkStamp(corner: 0.11) } else { InkCut(corner: side * 0.17).fill(.signal) }
            }
            .overlay {
                Text(verbatim: "?")
                    .font(lettering.font(Cut(.paper, .largeTitle, .heavy), points: side * (isLarge ? 0.84 : 0.94)))
                    .blendMode(.destinationOut)
            }
            .compositingGroup()
        }
        .aspectRatio(1, contentMode: .fit)
    }
}
