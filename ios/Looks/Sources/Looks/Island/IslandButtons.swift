import SwiftUI

/// What the button for stopping, pausing and going on looks like.
public struct IslandButtonLabel: View {
    private let glyph: Glyph
    @Environment(\.look) private var look

    public init(_ glyph: Glyph) { self.glyph = glyph }

    public var body: some View {
        Sign(glyph)
            .typeset(\.heading)
            .frame(width: 46, height: 46)
            .contentShape(.rect)
            .background(.quiet, in: look.corners[\.island])
    }
}

/// What yes and no look like.
public struct IslandAnswerLabel: View {
    private let text: String
    private let isYes: Bool
    @Environment(\.look) private var look

    public init(_ text: String, isYes: Bool) {
        self.text = text
        self.isYes = isYes
    }

    public var body: some View {
        Text(text)
            .typeset(\.heading)
            .foregroundStyle(isYes ? .onSignal : .ink)
            .lineLimit(1)
            .frame(maxWidth: .infinity, minHeight: 36)
            .contentShape(.rect)
            .background(isYes ? .signal : .quiet, in: look.corners[\.island])
    }
}
