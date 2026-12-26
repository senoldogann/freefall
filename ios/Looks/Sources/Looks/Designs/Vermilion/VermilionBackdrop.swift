import SwiftUI

/// Handmade paper, as grey as stone.
struct VermilionBackdrop: View {
    @Environment(\.colors) private var colors

    var body: some View { Rectangle().fill(ShaderLibrary.bundle(.module).paper(.boundingRect, .color(colors.ground), .float(1.4))) }
}
