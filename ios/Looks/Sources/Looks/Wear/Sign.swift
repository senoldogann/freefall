import SwiftUI

/// A sign in the set of the look that is worn. It is as large and as bold as text in its place would be, and silent for
/// VoiceOver: what it stands on says what it means.
public struct Sign: View {
    let glyph: Glyph
    @Environment(\.look) private var look

    public init(_ glyph: Glyph) { self.glyph = glyph }

    public var body: some View { Image(decorative: glyph.name(in: look.glyphs), bundle: .module) }
}
