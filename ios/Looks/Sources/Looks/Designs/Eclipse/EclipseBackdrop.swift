import SwiftUI

/// The sky at noon, while it is night for some minutes.
struct EclipseBackdrop: View {
    @Environment(\.colors) private var colors

    var body: some View {
        Rectangle().fill(ShaderLibrary.bundle(.module).nightSky(.boundingRect, .color(colors.ground), .color(Shade(0x231A12, opacity: 0.8).color)))
    }
}
