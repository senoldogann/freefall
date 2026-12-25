import SwiftUI

struct PrismBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0x5B4B8A, opacity: 1).color, kind: .tile) }
}
