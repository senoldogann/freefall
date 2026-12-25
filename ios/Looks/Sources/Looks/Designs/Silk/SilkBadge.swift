import SwiftUI

struct SilkBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, isRound: false) }
}
