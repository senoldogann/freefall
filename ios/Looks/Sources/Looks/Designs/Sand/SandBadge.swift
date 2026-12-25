import SwiftUI

struct SandBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0xB8862F, kind: .mandala) }
}
