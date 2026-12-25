import SwiftUI

struct MercuryBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0x8B939E, kind: .orb) }
}
