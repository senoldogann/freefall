import SwiftUI

/// One sheet of brushed titanium.
struct TitaniumBackdrop: View {
    @Environment(\.colors) private var colors

    var body: some View { Rectangle().fill(ShaderLibrary.bundle(.module).titanium(.boundingRect, .color(colors.card), .color(colors.signal), .float(0.355))) }
}
