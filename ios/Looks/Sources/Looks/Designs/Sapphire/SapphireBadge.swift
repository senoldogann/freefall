import SwiftUI

struct SapphireBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0x0369A1, opacity: 1).color, kind: .ring) }
}
