import SwiftUI

/// Ivory paper.
struct EditorialBackdrop: View {
    @Environment(\.colors) private var colors

    var body: some View { Rectangle().fill(ShaderLibrary.bundle(.module).paper(.boundingRect, .color(colors.ground), .float(1))) }
}
