import SwiftUI

struct StripBackdrop: View {
    @Environment(\.colors) private var colors

    var body: some View { Rectangle().fill(ShaderLibrary.bundle(.module).titanium(.boundingRect, .color(colors.card), .color(colors.signal), .float(-1))) }
}
