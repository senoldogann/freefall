import SwiftUI

/// A bright studio by day, a dark one at night.
struct LiquidBackdrop: View {
    @Environment(\.colors) private var colors
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        Rectangle().fill(ShaderLibrary.bundle(.module).studioAir(
            .boundingRect, .color(colors.ground), .color(scheme == .dark ? Shade(0x2A4660, opacity: 0.85).color : Shade(0xFFFFFF, opacity: 0.95).color),
            .color(scheme == .dark ? Shade(0x020407, opacity: 0.9).color : Shade(0xC6D9EC, opacity: 0.75).color), .float(0.6)
        ))
    }
}
