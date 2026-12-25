import SwiftUI

struct VermilionBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0xC4342A, opacity: 1).color, kind: .sun) }
}
