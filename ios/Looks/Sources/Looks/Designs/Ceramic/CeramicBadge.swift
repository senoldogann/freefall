import SwiftUI

struct CeramicBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, isRound: true) }
}
