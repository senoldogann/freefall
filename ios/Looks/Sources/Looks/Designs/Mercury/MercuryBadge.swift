import SwiftUI

struct MercuryBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0x8B939E, opacity: 1).color, kind: .orb) }
}
