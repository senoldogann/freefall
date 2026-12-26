import SwiftUI

/// The water comes in from above the screen, the drop hangs into the middle, and the words stand where it will land. What one
/// could ask lies in a row at the bottom, to be pushed sideways.
struct DropHome: View {
    let parts: HomeParts
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        GeometryReader { area in
            Scrolling(fade: 36) {
                VStack(spacing: 18) {
                    parts.stage
                        .frame(height: area.size.height * share)
                        .overlay(alignment: .top) { bar }
                    VStack(spacing: 18) {
                        parts.notices
                        parts.words
                        parts.question
                        parts.permission
                    }
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, textSize.isAccessibilitySize ? 14 : 24)
                    parts.ideas(.strip).padding(.horizontal, 24).padding(.top, 6)
                }
                .padding(.bottom, 40)
                .frame(minHeight: area.size.height, alignment: .top)
            }
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
    }

    private var bar: some View {
        HStack {
            parts.wordmark
            Spacer(minLength: 0)
            parts.corner
        }
        .dynamicTypeSize(.large)
        .padding(.horizontal, 20)
        .padding(.top, 4)
    }

    /// How much of the screen the drop gets: the most while it falls, the least where there is much to read.
    private var share: Double {
        if parts.isUnfolded { return 0.21 }
        if textSize.isAccessibilitySize { return 0.3 }
        if parts.isAskingForPermission { return 0.4 }
        return switch parts.flight.phase {
        case .working: parts.state.steps.isEmpty ? 0.64 : 0.46
        case .asking: 0.4
        case .idle: parts.hasIdeas ? 0.54 : 0.68
        case .listening: 0.54
        case .landed, .failed: 0.58
        }
    }
}
