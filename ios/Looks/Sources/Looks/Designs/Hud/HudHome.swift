import SwiftUI

/// The stage from edge to edge, below it what is said in the corners of a sight, then the log at the left. The altitude has the
/// right edge of the screen for itself, from the top of the jump to the ground above the controls.
struct HudHome: View {
    let parts: HomeParts
    @Environment(\.dynamicTypeSize) private var textSize
    @Environment(\.verticalSizeClass) private var height

    var body: some View {
        VStack(spacing: 0) {
            title
            if height == .compact { wide } else { tall }
        }
        .overlay(alignment: .trailing) {
            if hasScale {
                HudAltitude(flight: parts.flight)
                    .hudAmber(during: parts.flight.phase)
                    .frame(width: 84)
                    .padding(.top, 68)
                    // the keyboard covers it and does not squeeze it
                    .ignoresSafeArea(.keyboard, edges: .bottom)
            }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) { parts.controls }
    }

    private var title: some View {
        HStack {
            parts.wordmark
            Spacer(minLength: 0)
            parts.corner
        }
        .dynamicTypeSize(.large)
        .padding(.leading, 20)
        .padding(.trailing, 16)
        .frame(height: 54)
    }

    private var tall: some View {
        Scrolling(fade: 40) {
            VStack(alignment: .leading, spacing: 8) {
                notices
                parts.stage.frame(height: stageHeight).mask { HudWindscreen(margin: hasScale ? 60 : 0) }
                reading
            }
            .padding(.vertical, 8)
        }
    }

    /// With the phone on its side the text stands next to the stage.
    private var wide: some View {
        HStack(spacing: 0) {
            parts.stage
            Scrolling(fade: 40) {
                VStack(alignment: .leading, spacing: 8) {
                    notices
                    reading
                }
                .padding(.vertical, 8)
            }
        }
    }

    private var notices: some View { parts.notices.hudAmber().padding(column) }

    private var reading: some View {
        VStack(alignment: .leading, spacing: 24) {
            HudTarget(parts: parts)
            parts.permission
            if parts.hasIdeas {
                parts.ideas(.lines).hudLog()
                    .padding(.leading, 16)
                    .overlay(alignment: .leading) { Rectangle().fill(.line).frame(width: 1) }
            }
        }
        .padding(column)
    }

    /// Very large text needs the room, and so do the rows of an answer. The jump is over then.
    private var hasScale: Bool { !textSize.isAccessibilitySize && !parts.isUnfolded }
    private var column: EdgeInsets { EdgeInsets(top: 0, leading: 20, bottom: 0, trailing: hasScale ? 76 : 20) }

    /// While it listens and works there is no log, and the fall gets its room, unless what was said needs it. Very large text
    /// needs it, too, and a question most of all.
    private var stageHeight: CGFloat {
        let phase = parts.flight.phase
        if parts.isUnfolded { return 100 }
        switch textSize {
        case .accessibility3, .accessibility4, .accessibility5: return phase == .asking ? 120 : 190
        case .accessibility1, .accessibility2: return 250
        default:
            let isFalling = phase == .listening || phase == .working, isLong = parts.spoken.count > (textSize > .xLarge ? 60 : 120)
            return isFalling && !isLong ? 460 : parts.isAskingForPermission ? 215 : parts.hasIdeas || phase == .asking || parts.isLong ? 300 : 400
        }
    }
}

/// What is said, or asked, held by four corners. A question closes them.
private struct HudTarget: View {
    let parts: HomeParts
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        ZStack(alignment: .topLeading) {
            parts.words.hudSentence(of: parts.spoken.count)
            parts.question
        }
        .padding(.horizontal, margin)
        .padding(.top, 14)
        .padding(.bottom, 10)
        .overlay { HudCorners(arm: 16, cut: 6, closed: isAsking ? 1 : 0).stroke(.signal, lineWidth: 1.5) }
        .hudAmber(during: parts.flight.phase)
    }

    private var isAsking: Bool { parts.flight.phase == .asking }
    /// The longest words in the largest letters need nearly the whole width, but nothing may touch a closed frame.
    private var margin: CGFloat { !textSize.isAccessibilitySize ? 16 : isAsking ? 12 : 4 }
}

/// Lets the stage end softly where the scale begins, and leaves its light alone above and below.
private struct HudWindscreen: View {
    let margin: CGFloat

    var body: some View {
        HStack(spacing: 0) {
            Rectangle()
            if margin > 0 {
                LinearGradient(colors: [.black, .clear], startPoint: .leading, endPoint: .trailing).frame(width: 12)
                Color.clear.frame(width: margin - 6)
            }
        }
        .padding(.vertical, -12)
    }
}
