import SwiftUI

struct HologramBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0xC9C0E4, kind: .torus) }
}
