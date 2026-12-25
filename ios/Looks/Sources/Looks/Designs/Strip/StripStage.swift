import SwiftUI

/// Lamps in slots that are milled into the titanium.
struct StripStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        Rectangle()
            .fill(ShaderLibrary.bundle(.module).ledger(.boundingRect, .float(flight.time), .float(flight.level), .color(colors.signal)))
            .padding(.vertical, 26)
            .contentShape(.rect)
            .opacity(flight.isPressed ? 0.8 : 1)
            .accessibilityHidden(true)
    }
}
