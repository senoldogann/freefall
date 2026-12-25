import SwiftUI

struct EditorialBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0x1A1A1A, kind: .tile) }
}
