import SwiftUI

struct StripBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0xE24E00, opacity: 1).color, kind: .wave) }
}
