import SwiftUI

/// Draws text whole. The tails of these letters reach below their line, and iOS cuts off what leaves the frame of a text.
struct InkLetters: TextRenderer {
    var displayPadding: EdgeInsets { EdgeInsets(top: 8, leading: 0, bottom: 16, trailing: 0) }

    func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        for line in layout { context.draw(line) }
    }
}
