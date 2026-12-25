import SwiftUI

/// A studio of graphite.
struct MercuryBackdrop: View {
    @Environment(\.colors) private var colors

    var body: some View {
        Rectangle().fill(ShaderLibrary.bundle(.module).studioAir(
            .boundingRect, .color(colors.ground), .color(Shade(0x3A414B, opacity: 0.70).color), .color(Shade(0x050608, opacity: 0.85).color), .float(0.6)
        ))
    }
}
