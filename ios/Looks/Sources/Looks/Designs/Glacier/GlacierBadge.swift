import SwiftUI

struct GlacierBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0xB9D4E4, kind: .ice) }
}
