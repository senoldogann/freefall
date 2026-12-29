import SwiftUI

/// While it listens, the island asks him to speak, on the strong colour. Nothing else beside the camera is ever filled with it, so nobody has to
/// know a sign to see at a glance whether he is heard (chosen by the owner from three drawings, 2026-12-28).
struct ListeningWord: View {
    /// Apple gives 62.33 points a side on a screen of 430 by 932 and names none of 440 by 956 (Human Interface Guidelines, Live Activities). The
    /// round end and the camera take five each, as with the countdown of a timer.
    static let width: CGFloat = 52
    /// iOS cuts off what is higher beside the camera (measured on an iPhone 17 Pro Max, 2026-12-25).
    static let height: CGFloat = 26

    /// The word alone, so that a test can tell how much room it takes.
    struct Letters: View {
        @Environment(\.look) private var look
        @Environment(\.lettering) private var lettering

        var body: some View { Text(localized("Söyle")).font(lettering.font(Cut(look.type.heading.family, .subheadline, .bold), points: 15.5)).lineLimit(1) }
    }

    @Environment(\.look) private var look

    var body: some View {
        Letters()
            .minimumScaleFactor(0.7)
            .foregroundStyle(.onSignal)
            .padding(.horizontal, 6)
            // the dots of the ö and the tail of the y pull the word up by a hair
            .offset(y: 0.5)
            .frame(width: Self.width, height: Self.height)
            .background(.signal, in: look.corners[\.island])
    }
}

/// The same where another app is in the island, too, and there is no room for a word.
struct ListeningDot: View {
    let size: CGFloat
    @Environment(\.look) private var look

    /// A wave that stands still: iOS draws nothing between two messages.
    private static let bars = [0.5, 1, 0.35, 0.8, 0.45]

    var body: some View {
        HStack(spacing: size * 0.07) {
            ForEach(Array(Self.bars.enumerated()), id: \.offset) { _, bar in
                // where nothing is round, the bars are not either
                RoundedRectangle(cornerRadius: look.corners.control > 0 && look.corners.style != .cut ? size * 0.045 : 0)
                    .frame(width: size * 0.09, height: size * 0.56 * bar)
            }
        }
        .foregroundStyle(.onSignal)
        .frame(width: size, height: size)
        .background(.signal, in: look.corners[\.island])
    }
}
