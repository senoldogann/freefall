import SwiftUI

struct LiquidBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0xD7E6F5, kind: .ring) }
}
