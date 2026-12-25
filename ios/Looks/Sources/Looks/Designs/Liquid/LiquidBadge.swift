import SwiftUI

struct LiquidBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0xD7E6F5, opacity: 1).color, kind: .ring) }
}
