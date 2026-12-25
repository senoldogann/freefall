import SwiftUI

struct ThumbBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0xE25B45, opacity: 1).color, kind: .sun) }
}
