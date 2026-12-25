import SwiftUI

/// One slab from the ceiling to the floor.
struct MarbleBackdrop: View {
    var body: some View { Rectangle().fill(ShaderLibrary.bundle(.module).slab(.boundingRect)) }
}
