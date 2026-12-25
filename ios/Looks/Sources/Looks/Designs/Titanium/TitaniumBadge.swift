import SwiftUI

struct TitaniumBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0xC9840A, opacity: 1).color, kind: .wave) }
}
