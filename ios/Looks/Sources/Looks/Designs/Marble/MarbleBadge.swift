import SwiftUI

struct MarbleBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0x8A9098, opacity: 1).color, kind: .marble) }
}
