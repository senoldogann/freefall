import SwiftUI

struct ObsidianBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0x7C3AED, opacity: 1).color, kind: .silk) }
}
