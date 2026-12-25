import SwiftUI

struct EclipseBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0xF5E6C8, opacity: 1).color, kind: .eclipse) }
}
