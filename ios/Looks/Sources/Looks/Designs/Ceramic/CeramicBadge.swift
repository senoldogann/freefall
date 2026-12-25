import SwiftUI

struct CeramicBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0xE67A2E, kind: .dial) }
}
