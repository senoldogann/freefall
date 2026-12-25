import SwiftUI

struct MagnetBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0x9AA3AE, kind: .tile) }
}
