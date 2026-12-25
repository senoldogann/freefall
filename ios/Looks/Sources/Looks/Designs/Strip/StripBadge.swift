import SwiftUI

struct StripBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, isRound: false) }
}
