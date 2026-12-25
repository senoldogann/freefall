import SwiftUI

/// The paper of the page.
struct ThumbBackdrop: View {
    @Environment(\.colors) private var colors

    var body: some View { Rectangle().fill(ShaderLibrary.bundle(.module).paper(.boundingRect, .color(colors.ground), .float(0.7))) }
}
