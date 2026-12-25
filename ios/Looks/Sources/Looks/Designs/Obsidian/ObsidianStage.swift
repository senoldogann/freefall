import SwiftUI

/// A stone of black glass. What the owner says burns inside it.
struct ObsidianStage: View {
    let flight: Flight

    var body: some View {
        GeometryReader { area in
            Rectangle()
                .fill(ShaderLibrary.bundle(.module).obsidian(.boundingRect, .float(min(area.size.width * 0.35, area.size.height * 0.42)), .float(flight.time), .float(flight.level)))
                .frame(width: area.size.width + 40, height: area.size.height + 150)
                .overlay { KitPhaseSign(flight: flight, scale: 0.17).offset(y: -area.size.height * 0.10) }
                .frame(width: area.size.width, height: area.size.height)
        }
        .contentShape(.rect)
        .scaleEffect(flight.isPressed ? 0.975 : 1)
    }
}
