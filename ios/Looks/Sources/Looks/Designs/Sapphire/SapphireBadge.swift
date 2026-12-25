import SwiftUI

struct SapphireBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0x0369A1, kind: .ring) }
}
