import SwiftUI

struct EclipseBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0xF5E6C8, kind: .eclipse) }
}
