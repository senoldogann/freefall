import SwiftUI

/// The polar night over a frozen lake.
struct AuroraBackdrop: View {
    /// Where the lake begins, from the top of the screen.
    static let shore = 0.60
    @Environment(\.colors) private var colors

    var body: some View { Rectangle().fill(ShaderLibrary.bundle(.module).polarNight(.boundingRect, .float(Self.shore), .color(colors.ground))) }
}
