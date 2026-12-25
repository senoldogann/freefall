import SwiftUI

struct GlacierBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0xB9D4E4, opacity: 1).color, kind: .ice) }
}
