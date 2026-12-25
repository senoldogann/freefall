import SwiftUI

struct AuroraBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0x0F766E, kind: .ring) }
}
