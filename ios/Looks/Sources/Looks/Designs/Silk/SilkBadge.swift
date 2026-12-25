import SwiftUI

struct SilkBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0x047857, opacity: 1).color, kind: .silk) }
}
