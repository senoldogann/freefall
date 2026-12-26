import SwiftUI

/// The word as high as the sheet allows, below it what was said, and at the foot a solid block with what one could ask and
/// with the controls.
struct PosterHome: View {
    let parts: HomeParts
    @Environment(\.dynamicTypeSize) private var textSize
    @Environment(\.accessibilityReduceMotion) private var isStill

    /// Everything begins at the same distance from the edge.
    static let margin: CGFloat = 16
    /// Above the word.
    private static let air: CGFloat = 14

    private var flight: Flight { parts.flight }
    private var isAsking: Bool { flight.phase == .asking }

    var body: some View {
        GeometryReader { sheet in
            Scrolling(fade: 0) {
                let layout = layout(on: sheet.size.height)
                layout {
                    parts.stage.padding(.top, Self.air)
                    text
                    if parts.hasIdeas { VStack { ideas }.transition(isStill ? .opacity : .move(edge: .bottom)) }
                }
                .multilineTextAlignment(.leading)
            }
            .clipShape(BetweenBars())
        }
        .safeAreaInset(edge: .top, spacing: 0) { header.modifier(HardCut()) }
        .safeAreaInset(edge: .bottom, spacing: 0) { bar }
        .printed(isAsking ? .alarm : .sheet)
    }

    /// Above an answer that is unfolded the word is small, however much of the sheet stays empty.
    private func layout(on height: CGFloat) -> PosterLayout {
        parts.isUnfolded ? PosterLayout(sheet: 0, least: HomeParts.smallStage + Self.air, usual: HomeParts.smallStage + Self.air) : PosterLayout(sheet: height, least: 150, usual: textSize.isAccessibilitySize ? 150 : 240)
    }

    private var header: some View {
        HStack {
            parts.wordmark
            Spacer(minLength: 0)
            parts.corner.printed(isAsking ? .bareAlarm : .bare)
        }
        .padding(.leading, Self.margin)
        // the sign ends where the word does, and the finger has more room than it
        .padding(.trailing, 6)
        .dynamicTypeSize(.large)
    }

    private var text: some View {
        VStack(alignment: .leading, spacing: 14) {
            parts.notices.printed(isAsking ? .alarm : .block)
            parts.words
                .typed(.fitting(parts.spoken))
                .modifier(WithoutFirstLine(isOn: flight.phase == .listening))
            parts.question
            parts.permission.printed(.block)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Self.margin)
        .padding(.vertical, 14)
    }

    private var ideas: some View {
        parts.ideas(.lines)
            .padding(.horizontal, Self.margin)
            .padding(.top, 14)
            // the last line disappears under the edge of the bar
            .padding(.bottom, -2)
            .background { Rectangle().fill(.ground).ignoresSafeArea(edges: .horizontal) }
            .printed(.foot)
    }

    private var bar: some View {
        parts.controls
            .typed(.bar)
            .padding(.vertical, -4)
            .background { PosterBar(phase: flight.phase).modifier(HardCut()) }
            .printed(isAsking ? .answers : .bar)
            .environment(\.locale, Locale(identifier: "tr_TR"))
    }
}

/// While listening, the first line of the words says the same as the gigantic word above it. It is left to VoiceOver then.
private struct WithoutFirstLine: ViewModifier {
    let isOn: Bool
    @Environment(\.dynamicTypeSize) private var textSize

    func body(content: Content) -> some View {
        let line = TextScale.size(PosterType.usual.style.state.style, textSize).line + 8
        content
            .padding(.top, isOn ? -line : 0)
            .clipShape(.rect.inset(by: isOn ? 0 : -40))
            // what is cut off lies over the word, which has to be pressed there, too
            .allowsHitTesting(!isOn)
    }
}

/// What scrolls ends where the header begins. At the sides it reaches to the edges of the screen.
private struct BetweenBars: Shape {
    func path(in rect: CGRect) -> Path { Path(rect.insetBy(dx: -200, dy: 0)) }
}

/// Colours do not fade into each other on this poster: one is there, then the other.
private struct HardCut: ViewModifier {
    func body(content: Content) -> some View { content.transaction { $0.animation = nil } }
}
