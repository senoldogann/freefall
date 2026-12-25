import SwiftUI

struct MagnetBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0x9AA3AE, opacity: 1).color, kind: .tile) }
}
