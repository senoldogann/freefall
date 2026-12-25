import SwiftUI

struct TitaniumBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0xC9840A, kind: .wave) }
}
