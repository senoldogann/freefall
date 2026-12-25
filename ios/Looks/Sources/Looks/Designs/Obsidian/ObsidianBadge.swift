import SwiftUI

struct ObsidianBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0x7C3AED, kind: .silk) }
}
