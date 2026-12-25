import SwiftUI

struct OrbitBackdrop: View {
    @Environment(\.colors) private var colors

    var body: some View {
        Rectangle().fill(ShaderLibrary.bundle(.module).nightSky(.boundingRect, .color(Shade(0x05080E, opacity: 1).color), .color(Shade(0x10203A, opacity: 0.75).color)))
    }
}
