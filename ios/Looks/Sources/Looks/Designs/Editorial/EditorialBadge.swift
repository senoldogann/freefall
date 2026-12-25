import SwiftUI

struct EditorialBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0x1A1A1A, opacity: 1).color, kind: .tile) }
}
