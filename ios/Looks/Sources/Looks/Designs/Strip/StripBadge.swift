import SwiftUI

struct StripBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0xE24E00, kind: .wave) }
}
