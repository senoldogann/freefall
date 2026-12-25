import SwiftUI

struct PrismBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, isRound: false) }
}
