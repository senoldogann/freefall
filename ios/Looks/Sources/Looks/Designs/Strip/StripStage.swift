import SwiftUI

/// Lamps in slots that are milled into the titanium. They show the sign, and the voice while the owner speaks.
struct StripStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            // the slots stay nearly square, however high the stage is
            let height = min(area.size.height - 16, area.size.width * 0.62)
            Rectangle()
                .fill(ShaderLibrary.bundle(.module).ledger(.boundingRect, .float(flight.time), .float(flight.level), .float(sign), .color(colors.light(in: flight.phase))))
                .frame(width: area.size.width, height: height)
                .frame(width: area.size.width, height: area.size.height)
        }
        .contentShape(.rect)
        .opacity(flight.isPressed ? 0.8 : 1)
        .accessibilityHidden(true)
    }

    /// The number of the sign in the shader. Below nought there is only the voice, and 4 is the light that runs.
    private var sign: Double {
        switch flight.phase {
        case .idle: 0
        case .listening: -1
        case .working: 4
        case .asking: 1
        case .landed: 2
        case .failed: 3
        }
    }
}
