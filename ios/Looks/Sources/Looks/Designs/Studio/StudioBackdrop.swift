import SwiftUI

/// A wall of walnut.
struct StudioBackdrop: View {
    @Environment(\.colors) private var colors

    var body: some View { Rectangle().fill(ShaderLibrary.bundle(.module).walnutWall(.boundingRect, .color(colors.ground))) }
}
