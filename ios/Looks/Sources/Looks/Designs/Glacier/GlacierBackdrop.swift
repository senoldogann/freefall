import SwiftUI

/// Cold light over snow.
struct GlacierBackdrop: View {
    @Environment(\.colors) private var colors

    var body: some View {
        Rectangle().fill(ShaderLibrary.bundle(.module).studioAir(
            .boundingRect, .color(colors.ground), .color(Shade(0xFFFFFF, opacity: 0.95).color), .color(Shade(0xAED6E9, opacity: 0.85).color), .float(0.62)
        ))
    }
}
