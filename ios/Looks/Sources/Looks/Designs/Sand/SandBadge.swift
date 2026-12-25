import SwiftUI

struct SandBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0xB8862F, opacity: 1).color, kind: .mandala) }
}
