import SwiftUI

struct PrismBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0x5B4B8A, kind: .tile) }
}
