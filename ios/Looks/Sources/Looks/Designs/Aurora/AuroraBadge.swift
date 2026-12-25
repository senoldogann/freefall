import SwiftUI

struct AuroraBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0x0F766E, opacity: 1).color, kind: .ring) }
}
