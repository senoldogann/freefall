import SwiftUI

struct MarbleBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0x8A9098, kind: .marble) }
}
