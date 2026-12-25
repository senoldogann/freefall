import SwiftUI

/// The middle of the mandala, swept clean for the sign.
struct SandStage: View {
    let flight: Flight
    /// Of the whole mandala.
    static func radius(in size: CGSize) -> CGFloat { min(size.width * 0.46, size.height * 0.52) }

    var body: some View {
        GeometryReader { area in
            let middle = Self.radius(in: area.size) * 0.235
            KitPhaseSign(flight: flight, scale: 0.66)
                .frame(width: middle * 2, height: middle * 2)
                .scaleEffect(flight.isPressed ? 0.90 : 1)
                .frame(width: area.size.width, height: area.size.height)
        }
        .contentShape(.rect)
    }
}

/// A mandala that was strewn grain by grain. The voice makes the plate tremble on which it lies.
struct SandMandala: View {
    let flight: Flight
    let stage: CGRect
    @Environment(\.colors) private var colors

    var body: some View {
        Rectangle().fill(ShaderLibrary.bundle(.module).sand(
            .boundingRect, .float2(stage.midX, stage.midY), .float(SandStage.radius(in: stage.size)), .float(flight.time), .float(flight.level), .float(flight.phase == .working ? 1 : 0),
            .color(colors.light(in: flight.phase))
        ))
    }
}
