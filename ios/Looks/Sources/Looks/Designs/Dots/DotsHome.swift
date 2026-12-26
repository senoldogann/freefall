import SwiftUI

/// Nothing but tiles with narrow gaps: what there is to read above, and below it, where the thumb is, the display that is
/// pressed to talk. When the phone is turned they stand next to each other.
struct DotsHome: View {
    let parts: HomeParts
    @Environment(\.look) private var look
    @Environment(\.family) private var family
    @Environment(\.dynamicTypeSize) private var textSize

    private static let gap: CGFloat = 10
    private static let margin: CGFloat = 20

    var body: some View {
        VStack(spacing: 0) {
            VStack(spacing: Self.gap) {
                HStack {
                    parts.wordmark
                    Spacer(minLength: 0)
                    parts.corner
                }
                .dynamicTypeSize(.large)
                GeometryReader { area in
                    let isLying = area.size.width > 1.6 * area.size.height
                    let height = isLying ? area.size.height : displayHeight(in: area.size)
                    let board = isLying ? AnyLayout(HStackLayout(alignment: .top, spacing: Self.gap)) : AnyLayout(VStackLayout(spacing: 0))
                    board {
                        reading(height: isLying ? height : max(area.size.height - height - Self.gap, 0))
                        parts.stage.frame(width: isLying ? height : area.size.width, height: height)
                    }
                }
                .animation(look.motion.flow, value: isTight)
            }
            .padding(.horizontal, Self.margin)
            parts.controls
        }
    }

    /// With the gap below it. There everything vanishes that goes on, so that a tile that fits keeps its lower edge.
    private func reading(height: CGFloat) -> some View {
        Scrolling(fade: Self.gap) {
            VStack(alignment: .leading, spacing: Self.gap) {
                parts.notices
                VStack(alignment: .leading, spacing: 0) {
                    parts.words
                    parts.question
                }
                .padding(textSize.isAccessibilitySize ? 12 : 16)
                // whatever room is left belongs to the words
                .frame(maxHeight: .infinity, alignment: .top)
                .surface(.card, in: look.corners[\.card])
                parts.permission
                parts.ideas(.cards)
            }
            .multilineTextAlignment(.leading)
            .padding(.bottom, Self.gap)
            .frame(minHeight: height + Self.gap, alignment: .top)
        }
        .frame(height: height + Self.gap)
        // a word of twelve letters made of dots would not fit in a line any more
        .environment(\.family, family ?? (textSize >= .accessibility3 ? .sanFrancisco : nil))
    }

    /// The display is a square and gives up height to the text in steps, with two more columns of dots each time, so that they
    /// stay equally far from all four edges. In whole points, or the last tile would not reach down to it.
    private func displayHeight(in area: CGSize) -> CGFloat {
        let most = parts.isUnfolded ? min(HomeParts.smallStage + 4, area.height) : area.height * (isTight ? 0.3 : 0.56)
        guard most > 0 else { return 0 }
        let rows = CGFloat(DotsPicture.displayRows + 1), steps = max(((area.width / most - 1) * rows / 2).rounded(.up), 0)
        return (area.width * rows / (rows + 2 * steps)).rounded()
    }

    /// Whether there is more to read than fits above a square: very large letters, a long answer, or what iOS has to be asked for.
    private var isTight: Bool {
        let flight = parts.flight
        // the text that would go out is set smaller
        let letters = flight.inquiry.map { $0.content.count / 2 } ?? parts.spoken.count
        return textSize.isAccessibilitySize || letters > 130 || parts.isAskingForPermission
    }
}
