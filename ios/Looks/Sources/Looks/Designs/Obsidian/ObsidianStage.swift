import SwiftUI

struct ObsidianStage: View {
    let flight: Flight
    var body: some View {
        KitRibbon(flight: flight, colors: [Shade(0xC084FC, opacity: 1).color, Shade(0x22D3EE, opacity: 1).color, Shade(0xF472B6, opacity: 1).color])
            .padding(.horizontal, 24)
            .contentShape(.rect)
    }
}
