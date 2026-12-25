import SwiftUI

struct MercuryBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, isRound: false) }
}
