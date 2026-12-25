import SwiftUI

struct HologramBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0xC9C0E4, opacity: 1).color, kind: .torus) }
}
