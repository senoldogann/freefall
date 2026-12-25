import SwiftUI

/// A studio of graphite.
struct MercuryBackdrop: View {
    @Environment(\.colors) private var colors

    var body: some View {
        Rectangle().fill(ShaderLibrary.bundle(.module).studioAir(
            .boundingRect, .color(colors.ground), .color(Shade(0x4A515C, opacity: 0.75).color), .color(Shade(0x050608, opacity: 0.85).color), .float(0.6)
        ))
    }
}
