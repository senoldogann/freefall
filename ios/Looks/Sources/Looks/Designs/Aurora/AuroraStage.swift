import SwiftUI

/// The light of the north. It breathes by itself, and flares up while the owner speaks.
struct AuroraStage: View {
    let flight: Flight

    var body: some View {
        KitLight(shader: ShaderLibrary.bundle(.module).northernLight(.boundingRect, .float(flight.time), .float(flight.level)), beyond: EdgeInsets(top: 150, leading: 20, bottom: 20, trailing: 20))
            .overlay(alignment: .bottom) { KitTalk(flight: flight).padding(.bottom, 6) }
            .contentShape(.rect)
    }
}
