import SwiftUI

struct GlowBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0xC4842A, opacity: 1).color, kind: .wave) }
}
