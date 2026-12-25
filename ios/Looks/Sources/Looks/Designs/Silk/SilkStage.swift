import SwiftUI

/// Silk that floats in front of black velvet, in another colour with every fold.
struct SilkStage: View {
    let flight: Flight

    var body: some View {
        KitLight(shader: ShaderLibrary.bundle(.module).silk(.boundingRect, .float(flight.time), .float(flight.level)), beyond: EdgeInsets(top: 170, leading: 30, bottom: 30, trailing: 30))
            .overlay(alignment: .bottomTrailing) { KitTalk(flight: flight).padding(.trailing, 14) }
            .contentShape(.rect)
    }
}
