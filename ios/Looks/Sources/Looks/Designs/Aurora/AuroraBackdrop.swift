import SwiftUI

/// The polar night over a frozen lake.
struct AuroraBackdrop: View {
    @Environment(\.colors) private var colors

    var body: some View { Rectangle().fill(ShaderLibrary.bundle(.module).polarNight(.boundingRect, .float(0.665), .color(colors.ground))) }
}
