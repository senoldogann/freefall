import SwiftUI

struct SapphireBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, isRound: true) }
}
