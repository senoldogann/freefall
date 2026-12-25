import SwiftUI

struct CeramicBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0xE67A2E, opacity: 1).color, kind: .dial) }
}
