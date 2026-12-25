import SwiftUI

struct GlowBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0xC4842A, kind: .wave) }
}
